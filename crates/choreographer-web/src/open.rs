//! Keeps the projects open that the user chose on the page. New work only starts while a client
//! has the project open, and the phone may be locked, so this does not depend on its requests.

use crate::daemon;
use crate::messages::ToPage;
use choreographer_client::{Client, Paths};
use choreographer_core::project::{Project, ProjectId, ProjectState};
use choreographer_core::protocol::{Command, Event, Opened, Reply, ServerMessage};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

/// How often to look whether the daemon is back, or whether a stopped project was started.
/// Neither sends an event.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// One entry, and so one connection to the daemon, for each project, until the program ends.
#[derive(Default)]
pub struct OpenProjects(Mutex<BTreeMap<ProjectId, Arc<OpenProject>>>);

/// What the pages of a project show now.
pub struct OpenProject {
    now: Mutex<ToPage>,
    changed: Condvar,
}

impl OpenProjects {
    /// Opens a project and keeps it open. While it is stopped, this only waits until somebody
    /// starts it.
    pub fn keep(&self, project: Project, paths: &Paths, tell: fn(&str)) {
        let id = project.id;
        self.0.lock().unwrap().entry(id).or_insert_with(|| {
            let open = Arc::new(OpenProject {
                now: Mutex::new(Known { project }.to_page()),
                changed: Condvar::new(),
            });
            let (kept, paths) = (open.clone(), paths.clone());
            thread::spawn(move || kept.keep(id, &paths, tell));
            open
        });
    }

    pub fn get(&self, id: ProjectId) -> Option<Arc<OpenProject>> {
        self.0.lock().unwrap().get(&id).cloned()
    }
}

impl OpenProject {
    /// Waits until there is something else than `last`, but not longer than `patience`.
    pub fn wait(&self, last: Option<&ToPage>, patience: Duration) -> ToPage {
        let now = self.now.lock().unwrap();
        let is_old = |now: &mut ToPage| Some(&*now) == last;
        let waited = self.changed.wait_timeout_while(now, patience, is_old);
        waited.unwrap().0.clone()
    }

    fn show(&self, message: ToPage) {
        *self.now.lock().unwrap() = message;
        self.changed.notify_all();
    }

    fn keep(&self, id: ProjectId, paths: &Paths, tell: fn(&str)) {
        let mut is_told = false;
        loop {
            let Err(problem) = self.follow(id, paths, &mut |project| {
                if !std::mem::replace(&mut is_told, true) {
                    tell(&format!(
                        "Opened {} from the page. Its work goes on until you pause it or end \
                         `choreographer web`.",
                        project.path.display()
                    ));
                }
            });
            self.show(problem);
            thread::sleep(LOOK_AGAIN);
        }
    }

    /// Shows the project until something goes wrong, such as the end of the daemon.
    fn follow(
        &self,
        id: ProjectId,
        paths: &Paths,
        on_open: &mut dyn FnMut(&Project),
    ) -> Result<Infallible, ToPage> {
        let mut client = daemon::connect(paths)?;
        let project = self.wait_for_start(&mut client, id)?;
        let path = project.path;
        let Reply::Opened(opened) = daemon::request(&mut client, Command::Open { path })? else {
            return Err(daemon::unexpected());
        };
        let mut known = Known::new(*opened);
        on_open(&known.project);
        self.show(known.to_page());
        // This drops the events from before the reply, which are already part of it.
        let (_sender, mut events) = client.split();
        loop {
            let message = events.next().map_err(|_| daemon::not_running())?;
            if let ServerMessage::Event(event) = message
                && known.apply(*event)
            {
                self.show(known.to_page());
            }
        }
    }

    /// To open a stopped project would start it, and only the user may do that. So this reads the
    /// state first, and waits while it is stopped.
    fn wait_for_start(&self, client: &mut Client, id: ProjectId) -> Result<Project, ToPage> {
        loop {
            let project = daemon::project(client, id)?;
            if may_open(project.state) {
                return Ok(project);
            }
            self.show(Known { project }.to_page());
            // This notices at once when the daemon ends.
            let waited = client.wait(LOOK_AGAIN);
            waited.map_err(|_| daemon::not_running())?;
        }
    }
}

fn may_open(state: ProjectState) -> bool {
    state != ProjectState::Stopped
}

/// What the page needs of an open project: first from [`Opened`], and then from the events.
struct Known {
    project: Project,
}

impl Known {
    fn new(opened: Opened) -> Self {
        Self {
            project: opened.project,
        }
    }

    /// Returns whether the page has to hear of it.
    fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::ProjectChanged { project } => self.project = project,
            _ => return false,
        }
        true
    }

    fn to_page(&self) -> ToPage {
        ToPage::Project {
            project: Box::new(self.project.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stopped_project_is_not_opened() {
        assert!(!may_open(ProjectState::Stopped));
        for state in [
            ProjectState::Active,
            ProjectState::Draining,
            ProjectState::Idle,
            ProjectState::Paused,
        ] {
            assert!(may_open(state), "{state}");
        }
    }
}
