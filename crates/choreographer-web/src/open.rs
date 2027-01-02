//! Keeps the projects open that the user chose on the page. New work only starts while a client
//! has the project open, and the phone may be locked, so this does not depend on its requests.

use crate::chat::{self, Chat};
use crate::daemon;
use crate::details;
use crate::graph;
use crate::ideas::Talks;
use crate::messages::{Arrangement, Handed, Need, Spent, TaskDetails, ToPage, Waiting};
use crate::news::Heard;
use crate::overview::{Kept, Shown};
use crate::settled;
use crate::theme::Settings;
use crate::usage;
use choreographer_client::{Client, Paths};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::{ProposalId, TaskId};
use choreographer_core::idea::IdeaId;
use choreographer_core::image::ImageId;
use choreographer_core::project::{Project, ProjectId, ProjectState};
use choreographer_core::protocol::{Command, Event, Opened, Reply, ServerMessage};
use choreographer_core::question::QuestionId;
use choreographer_core::seen::{SeenImage, SeenIn};
use choreographer_core::to_architect;
use choreographer_core::usage::Spending;
use jiff::Zoned;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How often to look whether the daemon is back, or whether a stopped project was started.
/// Neither sends an event.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

type OnNeeds = dyn Fn(&[Need]) + Send + Sync;

/// One entry, and so one connection to the daemon, for each project, until the program ends.
pub struct OpenProjects {
    all: Mutex<BTreeMap<ProjectId, Arc<OpenProject>>>,
    /// Hears what waits in each of them, for the notifications.
    news: Sender<Heard>,
}

/// What the pages of a project show now.
pub struct OpenProject {
    now: Mutex<Now>,
    changed: Condvar,
    /// What `now` was made from, for what a page reads on request. Nothing if the project is not
    /// open.
    kept: Mutex<Option<Kept>>,
    /// The conversations about ideas, which only go to the pages that show them.
    pub talks: Talks,
    /// Gets what NEEDS YOU has when that changes, but nothing while the project is not open.
    on_needs: Box<OnNeeds>,
}

/// The conversation is on its own, because it changes much more often than the rest. A copy costs
/// little.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    shown: Arc<Shown>,
    /// Nothing if the project is not open.
    chat: Option<Chat>,
    /// Which color theme the settings name. Nothing if nobody knows it now.
    pub theme: Option<Settings>,
    /// Whether the project has an architect, the same way.
    has_architect: Option<bool>,
}

impl From<ToPage> for Now {
    fn from(first: ToPage) -> Self {
        Self {
            shown: Arc::new(first.into()),
            chat: None,
            theme: None,
            has_architect: None,
        }
    }
}

impl Now {
    pub fn with_theme(self, theme: Settings) -> Self {
        Self {
            theme: Some(theme),
            ..self
        }
    }

    /// The parts that a page does not have yet, if this is the last that it got.
    pub fn new_since<'a>(
        &'a self,
        last: Option<&'a Self>,
    ) -> impl Iterator<Item = Cow<'a, ToPage>> {
        let shown = self.shown.new_since(last.map(|last| &*last.shown));
        let had = last.and_then(|last| last.chat.as_ref());
        let chat = self.chat.as_ref().filter(|chat| had != Some(*chat));
        let chat = chat.map(|chat| Cow::Owned(chat.new_since(had)));
        let has_architect = self.has_architect;
        let new = has_architect.filter(|_| last.is_none_or(|l| l.has_architect != has_architect));
        new.map(|is_there| Cow::Owned(architect(is_there)))
            .into_iter()
            .chain(shown.map(Cow::Borrowed))
            .chain(chat)
    }

    /// Whether nothing else is new than the text that the planner writes.
    fn is_only_text(&self, last: Option<&Self>) -> bool {
        let Some(last) = last.filter(|last| {
            (&last.shown, &last.theme, last.has_architect)
                == (&self.shown, &self.theme, self.has_architect)
        }) else {
            return false;
        };
        let (Some(now), Some(last)) = (&self.chat, &last.chat) else {
            return false;
        };
        now.differs_only_in_text(last)
    }
}

impl OpenProjects {
    pub fn new(news: Sender<Heard>) -> Self {
        let all = Mutex::default();
        Self { all, news }
    }

    /// Opens a project and keeps it open. While it is stopped, this only waits until somebody
    /// starts it.
    pub fn keep(&self, project: Project, paths: &Paths, tell: fn(&str)) {
        let id = project.id;
        self.all.lock().unwrap().entry(id).or_insert_with(|| {
            let (news, name) = (self.news.clone(), name_of(&project));
            let on_needs = move |needs: &[Need]| {
                // It only fails when the program ends.
                let _ = news.send(Heard {
                    project: id,
                    name: name.clone(),
                    needs: needs.to_vec(),
                });
            };
            let open = Arc::new(OpenProject {
                now: Mutex::new(not_open(project)),
                changed: Condvar::new(),
                kept: Mutex::default(),
                talks: Talks::default(),
                on_needs: Box::new(on_needs),
            });
            let (kept, paths) = (open.clone(), paths.clone());
            thread::spawn(move || kept.keep(id, &paths, tell));
            open
        });
    }

    pub fn get(&self, id: ProjectId) -> Option<Arc<OpenProject>> {
        self.all.lock().unwrap().get(&id).cloned()
    }

    /// What waits in each project, as [`ToPage::Waiting`].
    pub fn waiting(&self) -> ToPage {
        // A copy, so that only one lock is held at a time.
        let all = self.all.lock().unwrap().clone();
        let known = all.into_iter().filter_map(|(id, open)| open.waiting(id));
        ToPage::Waiting {
            projects: known.collect(),
        }
    }

    /// What is left of the limits, as [`ToPage::Limits`]. It is the same for all projects. Nothing if
    /// none is open.
    pub fn limits(&self) -> Option<ToPage> {
        let all = self.all.lock().unwrap().clone();
        all.values().find_map(|open| {
            let now = open.now.lock().unwrap();
            now.shown.limits().cloned()
        })
    }
}

impl OpenProject {
    /// Waits until there is something else than `last`, but not longer than `patience`. If only
    /// the text that the planner writes is new, this waits until `text_from`.
    pub fn wait(&self, last: Option<&Now>, patience: Duration, text_from: Option<Instant>) -> Now {
        let end = Instant::now() + patience;
        let mut now = self.now.lock().unwrap();
        loop {
            let until = if last == Some(&*now) {
                end
            } else if now.is_only_text(last) {
                text_from.map_or(end, |from| from.min(end))
            } else {
                break;
            };
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            now = self.changed.wait_timeout(now, left).unwrap().0;
        }
        now.clone()
    }

    /// What waits for the user. Nothing if the project is not open.
    fn waiting(&self, project: ProjectId) -> Option<Waiting> {
        let now = self.now.lock().unwrap();
        Some(Waiting {
            project,
            name: name_of(now.shown.project()?),
            needs: now.shown.needs()?.to_vec(),
            with_architect: now.shown.with_architect()?.to_vec(),
        })
    }

    pub fn has_work(&self, work: AssignmentId) -> bool {
        self.now.lock().unwrap().shown.has_work(work)
    }

    pub fn has_failed(&self, work: AssignmentId) -> bool {
        self.now.lock().unwrap().shown.has_failed(work)
    }

    pub fn has_proposal(&self, proposal: ProposalId) -> bool {
        self.now.lock().unwrap().shown.has_proposal(proposal)
    }

    /// Whether this idea is part of the project, as far as the server knows now.
    pub fn has_idea(&self, idea: IdeaId) -> bool {
        let kept = self.kept.lock().unwrap();
        kept.as_ref().is_some_and(|kept| kept.has_idea(idea))
    }

    /// See [`Kept::architect_since`]. Nothing if the project is not open.
    pub fn architect_since(&self, idea: Option<IdeaId>) -> Option<i64> {
        let kept = self.kept.lock().unwrap();
        kept.as_ref()?.architect_since(idea)
    }

    /// Whether this question of the planner, or of the worker on this work, is open.
    pub fn has_question(&self, work: Option<AssignmentId>, question: QuestionId) -> bool {
        let kept = self.kept.lock().unwrap();
        let kept = kept.as_ref();
        kept.is_some_and(|kept| kept.question(work, question).is_some())
    }

    /// Since when the architect decides about this, if it does.
    pub fn with_architect(&self, what: Handed) -> Option<i64> {
        if let Handed::IdeaQuestion { idea, id } = what {
            return self.talks.with_architect(idea, id);
        }
        let kept = self.kept.lock().unwrap();
        match what {
            Handed::Proposal { id, .. } => kept.as_ref()?.proposal_with_architect(id),
            Handed::Question { work, id } => {
                kept.as_ref()?.question(work, id)?.with_architect_since()
            }
            Handed::IdeaQuestion { .. } => None,
        }
    }

    /// Nothing if the task is not in the plan, or the project is not open.
    pub fn task(&self, task: TaskId) -> Option<TaskDetails> {
        let kept = self.kept.lock().unwrap();
        details::task(kept.as_ref()?.known(), task)
    }

    /// Nothing if the project is not open.
    pub fn graph(&self, finished: bool) -> Option<Arrangement> {
        let kept = self.kept.lock().unwrap();
        Some(graph::arrange(kept.as_ref()?.known().plan, finished))
    }

    /// Nothing if the project is not open.
    pub fn spent(&self, spending: Spending, now: &Zoned) -> Option<Spent> {
        let kept = self.kept.lock().unwrap();
        Some(usage::spent(
            spending,
            &kept.as_ref()?.known().plan.graph,
            now,
        ))
    }

    /// Whether the pages show what is in the project.
    pub fn is_open(&self) -> bool {
        self.now.lock().unwrap().chat.is_some()
    }

    /// The file of an image in a conversation. Nothing if it is not there, or the project is not
    /// open.
    pub fn image(&self, image: ImageId) -> Option<String> {
        let with_planner = {
            let now = self.now.lock().unwrap();
            let chat = now.chat.as_ref();
            chat.and_then(|chat| chat.image(image).map(String::from))
        };
        with_planner.or_else(|| self.talks.image(image))
    }

    fn show(&self, now: Now) {
        {
            let mut before = self.now.lock().unwrap();
            let needs = now.shown.needs();
            if let Some(needs) = needs.filter(|needs| before.shown.needs() != Some(*needs)) {
                (self.on_needs)(needs);
            }
            *before = now;
        }
        self.changed.notify_all();
    }

    /// The rest stays as it is.
    fn show_chat(&self, chat: Option<Chat>) {
        self.now.lock().unwrap().chat = chat;
        self.changed.notify_all();
    }

    fn show_settings(&self, theme: Settings, has_architect: bool) {
        {
            let mut now = self.now.lock().unwrap();
            now.theme = Some(theme);
            now.has_architect = Some(has_architect);
        }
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
            *self.kept.lock().unwrap() = None;
            self.talks.end();
            self.show(problem.into());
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
        let mut opened = *opened;
        let seen = read_seen(paths, &opened)?;
        let mut chat = chat::Kept::new(&mut opened, seen);
        let mut theme = Settings {
            project: opened.project.theme.clone(),
            global: opened.settings.theme.take(),
        };
        // What the settings say counts only with an older daemon, which says nothing about projects.
        let mut general = opened.settings.has_architect;
        let mut own = opened.project.has_architect;
        let mut kept = Kept::new(opened);
        if !kept.has_decisions() {
            let path = kept.project().path.clone();
            kept = kept.with_decisions(settled::has_any(paths, path)?);
        }
        on_open(kept.project());
        let path = kept.project().path.clone();
        let plan = kept.known().plan.clone();
        let shown = Arc::new(kept.shown());
        *self.kept.lock().unwrap() = Some(kept);
        self.show(Now {
            shown,
            chat: chat.shown(),
            theme: Some(theme.clone()),
            has_architect: Some(own.unwrap_or(general)),
        });
        // This drops the events from before the reply, which are already part of it.
        let (sender, mut events) = client.split();
        self.talks.begin(sender, path, plan);
        loop {
            let message = events.next().map_err(|_| daemon::not_running())?;
            let event = match message {
                ServerMessage::Event(event) => event,
                ServerMessage::Response { id, result } => {
                    self.talks.answered(id, result);
                    continue;
                }
            };
            self.talks.apply(&event);
            let is_chat_new = chat.apply(&event);
            match &*event {
                Event::ProjectChanged { project } => {
                    own = project.has_architect;
                    theme.project.clone_from(&project.theme);
                }
                Event::SettingsChanged { settings } => {
                    general = settings.has_architect;
                    theme.global.clone_from(&settings.theme);
                    self.show_settings(theme.clone(), own.unwrap_or(general));
                }
                _ => {}
            }
            if let Some(new) = self.apply(*event) {
                self.show(Now {
                    shown: Arc::new(new),
                    chat: chat.shown(),
                    theme: Some(theme.clone()),
                    has_architect: Some(own.unwrap_or(general)),
                });
            } else if is_chat_new {
                self.show_chat(chat.shown());
            }
        }
    }

    /// Returns what the pages show now, if they may have to hear of it.
    fn apply(&self, event: Event) -> Option<Shown> {
        let mut kept = self.kept.lock().unwrap();
        let kept = kept.as_mut()?;
        kept.apply(event).then(|| kept.shown())
    }

    /// To open a stopped project would start it, and only the user may do that. So this reads the
    /// state first, and waits while it is stopped.
    fn wait_for_start(&self, client: &mut Client, id: ProjectId) -> Result<Project, ToPage> {
        loop {
            let (projects, global) = daemon::status(client)?;
            let project = daemon::find(projects, id)?;
            if may_open(project.state) {
                return Ok(project);
            }
            let theme = Settings {
                project: project.theme.clone(),
                global,
            };
            self.show(not_open(project).with_theme(theme));
            // This notices at once when the daemon ends.
            let waited = client.wait(LOOK_AGAIN);
            waited.map_err(|_| daemon::not_running())?;
        }
    }
}

/// The images that the planner opened since the oldest message of `opened`. This has a connection of
/// its own, because the events on the other one must wait meanwhile. An image can also be in them.
fn read_seen(paths: &Paths, opened: &Opened) -> Result<Vec<SeenImage>, ToPage> {
    let from = chat::oldest(opened);
    let command = Command::ListSeen {
        path: opened.project.path.clone(),
        of: SeenIn::Conversation { from },
    };
    match daemon::request(&mut daemon::connect(paths)?, command)? {
        Reply::Seen { images } => Ok(images),
        _ => Err(daemon::unexpected()),
    }
}

pub fn may_open(state: ProjectState) -> bool {
    state != ProjectState::Stopped
}

/// What the page calls it, see `nameOf` in `status.ts`.
fn name_of(project: &Project) -> String {
    let path = &project.path;
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn architect(is_there: bool) -> ToPage {
    ToPage::Architect {
        is_there,
        not_set_up: to_architect::NOT_SET_UP.into(),
        no_question: to_architect::NO_QUESTION.into(),
        still_asked: to_architect::STILL_ASKED.into(),
    }
}

/// What the page shows of a project that is not open.
fn not_open(project: Project) -> Now {
    let project = Box::new(project);
    let overview = None;
    ToPage::Project { project, overview }.into()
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

    #[test]
    fn what_waits_in_all_open_projects_is_sent_and_nothing_of_others() {
        let project = |id: i64, state: &str| -> Project {
            let nothing = serde_json::json!({ "micro_usd": 0, "is_minimum": false });
            let project = serde_json::json!({
                "id": id, "path": format!("/code/shop{id}"), "state": state, "clients": 1, "runs": 0,
                "max_workers": 4, "planning": false, "problem": null, "mistakes": ["A typo"],
                "untrusted": [], "usage": { "total": nothing, "planner": nothing },
            });
            serde_json::from_value(project).unwrap()
        };
        let need = |title: &str| Need {
            icon: crate::messages::Icon::Review,
            words: "Review".into(),
            about: None,
            since: None,
            tasks: Vec::new(),
            title: title.into(),
        };
        let shown = |project: Project, needs: &[Need]| {
            let overview = Some(crate::messages::Overview {
                needs: needs.to_vec(),
                with_architect: Vec::new(),
                agents: Vec::new(),
            });
            let project = Box::new(project);
            Now::from(ToPage::Project { project, overview })
        };
        let all = OpenProjects::new(std::sync::mpsc::channel().0);
        for (id, now) in [
            (
                1,
                shown(project(1, "active"), &[need("Pay"), need("Log in")]),
            ),
            (2, shown(project(2, "idle"), &[])),
            // It has a mistake in its settings, but the page shows nothing of a stopped project.
            (3, not_open(project(3, "stopped"))),
            (4, daemon::not_running().into()),
            (5, shown(project(5, "paused"), &[need("Search")])),
        ] {
            let open = OpenProject {
                now: Mutex::new(now),
                changed: Condvar::new(),
                kept: Mutex::default(),
                talks: Talks::default(),
                on_needs: Box::new(|_| {}),
            };
            all.all
                .lock()
                .unwrap()
                .insert(ProjectId(id), Arc::new(open));
        }
        let waiting = |id: i64, needs: &[Need]| Waiting {
            project: ProjectId(id),
            name: format!("shop{id}"),
            needs: needs.to_vec(),
            with_architect: Vec::new(),
        };
        let expected = ToPage::Waiting {
            projects: vec![
                waiting(1, &[need("Pay"), need("Log in")]),
                waiting(2, &[]),
                waiting(5, &[need("Search")]),
            ],
        };
        assert_eq!(all.waiting(), expected);
    }

    #[test]
    fn a_growing_text_sends_nothing_else_and_not_too_often() {
        let opened = serde_json::json!({
            "project": {
                "id": 3, "path": "/code/shop", "state": "active", "clients": 1, "runs": 0,
                "max_workers": 4, "planning": true, "problem": null, "mistakes": [],
                "untrusted": [], "usage": {
                    "total": { "micro_usd": 0, "is_minimum": false },
                    "planner": { "micro_usd": 0, "is_minimum": false },
                },
            },
            "assignments": [], "history": [], "plan": choreographer_core::protocol::Plan::default(),
            "chat": [], "planner_read": null, "questions": [], "planner_activity": null,
            "planner_now": null, "planner_text": "One", "limits": {}, "settings": {
                "notifications": false, "animations": false, "models": [],
                "approach_first": "never",
            },
        });
        let mut opened = serde_json::from_value(opened).unwrap();
        let mut chat = chat::Kept::new(&mut opened, Vec::new());
        let before = Now {
            shown: Arc::new(Kept::new(opened).shown()),
            chat: chat.shown(),
            theme: None,
            has_architect: Some(false),
        };
        let project = OpenProject {
            now: Mutex::new(before.clone()),
            changed: Condvar::new(),
            kept: Mutex::default(),
            talks: Talks::default(),
            on_needs: Box::new(|_| {}),
        };
        let text = " two".into();
        assert!(chat.apply(&Event::PlannerText { from: 3, text }));
        project.show_chat(chat.shown());

        // Its time is over at once, and that of everything else never.
        let never = Duration::from_secs(3600);
        let now = project.wait(Some(&before), never, Some(Instant::now()));
        let parts: Vec<_> = now.new_since(Some(&before)).collect();
        assert!(matches!(&parts[..], [part] if matches!(**part, ToPage::Conversation { .. })));
        // Until then it waits, here for as long as its patience lasts.
        let start = Instant::now();
        let patience = Duration::from_millis(20);
        project.wait(Some(&before), patience, Some(start + never));
        assert!(start.elapsed() >= patience);
    }
}
