//! Keeps copies of the images that workers, reviewers and the planner open, because their files are
//! often temporary. They are apart from the images of the user, and agents do not hear of them.

use crate::agent::{AgentEvent, Opened};
use crate::server::{Server, State};
use crate::store::{Owner, RunId, seen::Limits};
use crate::supervise::now;
use crate::{Error, Result};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use choreographer_client::{Paths, images};
use choreographer_core::activity::{CallState, Entry, What};
use choreographer_core::image::MAX_BYTES;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::Event;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;
use tracing::warn;

const LIMITS: Limits = Limits {
    bytes: 500_000_000,
    age: 30 * 24 * 60 * 60 * 1000,
};
/// How often old images are removed if no new ones come.
const INTERVAL: Duration = Duration::from_secs(60 * 60);

/// The name of a file and its content.
type Picture = (String, Vec<u8>);

impl Server {
    /// Keeps the images among these events, and names them in the entries of their calls. Whatever
    /// goes wrong, the run goes on.
    pub(crate) fn keep_opened(
        &self,
        owner: Owner,
        run: RunId,
        project: ProjectId,
        events: Vec<AgentEvent>,
    ) -> Vec<AgentEvent> {
        let mut all_opened = Vec::new();
        let mut others = Vec::new();
        for event in events {
            match event {
                AgentEvent::Opened(opened) => all_opened.push(opened),
                event => others.push(event),
            }
        }
        // Clients show nothing of what the agent of an idea or the architect opens.
        if matches!(owner, Owner::Idea(_) | Owner::Architect(_)) {
            return others;
        }
        for opened in all_opened {
            // Without the lock, because an image can be large.
            let pictures = pictures(&self.paths, project, &opened);
            if pictures.is_empty() {
                continue;
            }
            let (files, error) = self
                .state()
                .keep_pictures(owner, project, &opened, pictures);
            if let Some(error) = error {
                warn!(%error, run = run.0, "could not keep an image that an agent opened");
            }
            for event in &mut others {
                if let AgentEvent::Did(entry) = event
                    && entry.id == opened.entry
                    && let What::Call(call) = &mut entry.what
                {
                    call.images.clone_from(&files);
                }
            }
        }
        others
    }

    /// Removes old images from time to time, as long as the daemon runs.
    pub(crate) fn limit_seen_images(&self) {
        loop {
            let limited = self.state().limit_all_seen(now());
            if let Err(error) = limited {
                warn!(%error, "could not remove old images that agents opened");
            }
            thread::sleep(INTERVAL);
        }
    }
}

/// What can be kept, without images of the user.
fn pictures(paths: &Paths, project: ProjectId, opened: &Opened) -> Vec<Picture> {
    let attached = images::directory(paths, project);
    // The agent may get a smaller version, so the content alone does not show it.
    let path = opened.path.as_ref().map(Path::new);
    if path.is_some_and(|path| path.starts_with(&attached)) {
        return Vec::new();
    }
    let mut pictures: Vec<Picture> = Vec::new();
    for data in &opened.images {
        // Each 4 characters are at most 3 bytes.
        if data.len() as u64 / 4 * 3 > MAX_BYTES + 3 {
            continue;
        }
        let bytes = BASE64_STANDARD.decode(data).ok();
        let Some((bytes, ending)) = bytes.and_then(|bytes| images::check(bytes).ok()) else {
            continue;
        };
        let file = format!("{:x}.{ending}", Sha256::digest(&bytes));
        let is_known = pictures.iter().any(|(known, _)| *known == file);
        if !is_known && !attached.join(&file).exists() {
            pictures.push((file, bytes));
        }
    }
    pictures
}

impl State {
    /// Returns the files that were kept, and what went wrong with the next one.
    fn keep_pictures(
        &mut self,
        owner: Owner,
        project: ProjectId,
        opened: &Opened,
        pictures: Vec<Picture>,
    ) -> (Vec<String>, Option<Error>) {
        let mut files = Vec::new();
        for (file, bytes) in pictures {
            if let Err(error) = self.keep_picture(owner, project, opened, &file, &bytes) {
                return (files, Some(error));
            }
            files.push(file);
        }
        let error = self.limit_seen(project, &LIMITS, now()).err();
        (files, error)
    }

    fn keep_picture(
        &mut self,
        owner: Owner,
        project: ProjectId,
        opened: &Opened,
        file: &str,
        bytes: &[u8],
    ) -> Result<()> {
        let path = images::seen_directory(&self.paths, project).join(file);
        if !path.exists() {
            images::write(&path, bytes)?;
        }
        let entry = opened.entry;
        let image = (self.store).add_seen_image(project, entry, file, bytes.len(), now())?;
        if let Owner::Planner(_) = owner {
            self.publish(project, Event::PlannerSaw { image });
        }
        Ok(())
    }

    fn limit_all_seen(&mut self, now: i64) -> Result<()> {
        for project in self.store.projects()? {
            self.limit_seen(project.id, &LIMITS, now)?;
        }
        Ok(())
    }

    fn limit_seen(&mut self, project: ProjectId, limits: &Limits, now: i64) -> Result<()> {
        let kept = self.store.forget_seen_images(project, limits, now)?;
        // This also removes what a crash has left behind.
        let files = fs::read_dir(images::seen_directory(&self.paths, project));
        for file in files.into_iter().flatten().flatten() {
            let name = file.file_name();
            if !name.to_str().is_some_and(|name| kept.contains(name)) {
                fs::remove_file(file.path())?;
            }
        }
        Ok(())
    }

    /// Names the images again in the entries of a run whose output was read again.
    pub(crate) fn with_seen_images(
        &self,
        run: RunId,
        mut entries: Vec<Entry>,
    ) -> Result<Vec<Entry>> {
        let seen = self.store.seen_in_run(run)?;
        for entry in &mut entries {
            if let What::Call(call) = &mut entry.what
                // Its result, and not its beginning.
                && call.state != CallState::Running
            {
                let of_call = seen.iter().filter(|image| image.entry == entry.id);
                call.images = of_call.map(|image| image.file.clone()).collect();
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Reader;
    use crate::server::tests::state;
    use crate::store::Store;
    use choreographer_client::images::Problem;
    use choreographer_core::activity::EntryId;
    use choreographer_core::assignment::{AssignmentId, RunEnd};
    use choreographer_core::protocol::Speaker;
    use choreographer_core::seen::SeenIn;
    use choreographer_core::usage::RunKind;
    use serde_json::json;
    use std::sync::{Arc, Mutex, mpsc::channel};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nred";

    fn setup(temp: &Path) -> (Server, ProjectId) {
        let (paths, mut state) = state(temp);
        let project = state.store.project_at(temp).unwrap().id;
        let server = Server {
            state: Arc::new(Mutex::new(state)),
            paths: Arc::new(paths),
            stop: channel().0,
        };
        (server, project)
    }

    fn start(server: &Server, project: ProjectId) -> (AssignmentId, RunId) {
        let store = &mut server.state().store;
        let id = store.add_task(project, "Task", "x", Default::default());
        let id = id.unwrap();
        (id, store.start_run(id, RunKind::Work).unwrap())
    }

    /// The two lines of Claude Code when it opens an image, as version 2.1 writes them.
    fn lines(path: &str, bytes: &[u8]) -> [String; 2] {
        let input = json!({ "file_path": path });
        let call = json!({ "type": "tool_use", "id": "a", "name": "Read", "input": input });
        let data = BASE64_STANDARD.encode(bytes);
        let source = json!({ "type": "base64", "data": data, "media_type": "image/png" });
        let content = json!([{ "type": "image", "source": source }]);
        let result = json!({ "tool_use_id": "a", "type": "tool_result", "content": content });
        [
            json!({ "type": "assistant", "message": { "content": [call] } }).to_string(),
            json!({
                "type": "user",
                "message": { "role": "user", "content": [result] },
                "tool_use_result": { "type": "image" },
            })
            .to_string(),
        ]
    }

    /// The images that the entry of the call names.
    fn open(
        server: &Server,
        owner: Owner,
        run: RunId,
        project: ProjectId,
        path: &str,
        bytes: &[u8],
    ) -> Vec<String> {
        let mut reader = Reader::new(run.0);
        let mut named = Vec::new();
        for line in lines(path, bytes) {
            let events = reader.read(&line, Some(5));
            for event in server.keep_opened(owner, run, project, events) {
                if let AgentEvent::Did(entry) = event
                    && let What::Call(call) = entry.what
                {
                    assert_eq!(entry.id.number, 0);
                    named = call.images;
                }
            }
        }
        named
    }

    #[test]
    fn an_opened_image_is_kept_and_found_after_a_restart() {
        let temp = tempfile::tempdir().unwrap();
        let (server, project) = setup(temp.path());
        let (id, run) = start(&server, project);
        let owner = Owner::Assignment(id);
        let files = open(&server, owner, run, project, "/tmp/shot.png", PNG);
        assert_eq!(files.len(), 1);
        // The output of the run, which is read again after a restart.
        let directory = server.paths.runs().join(run.0.to_string());
        fs::create_dir_all(&directory).unwrap();
        let output = lines("/tmp/shot.png", PNG).join("\n");
        fs::write(directory.join(crate::supervise::OUTPUT), output).unwrap();

        let planner = Owner::Planner(project);
        let (first, turn) = {
            let store = &mut server.state().store;
            store.say(project, Speaker::User, "Look").unwrap();
            let first = store.say(project, Speaker::Planner, "I look").unwrap().id;
            (first, store.start_planner_run(project, &[]).unwrap())
        };
        open(&server, planner, turn, project, "/tmp/other.png", b"GIF89a");

        let mut state = server.state();
        state.store = Store::open(&temp.path().join("test.db")).unwrap();
        let of = |of| state.store.seen_images(project, of).unwrap();
        let of_work = of(SeenIn::Work { assignment: id });
        assert_eq!(of_work.len(), 1);
        assert_eq!((&of_work[0].file, of_work[0].after), (&files[0], None));
        let content = images::read_seen(&server.paths, project, &files[0]);
        assert_eq!(content, Ok((PNG.to_vec(), "png")));
        let of_planner = of(SeenIn::Conversation { from: first });
        assert_eq!(of_planner.len(), 1);
        assert_eq!(of_planner[0].entry.run, turn.0);
        assert_eq!(of_planner[0].after, Some(first));
        assert!(of(SeenIn::Conversation { from: first + 1 }).is_empty());

        let log = state.activity(id).unwrap();
        let What::Call(call) = &log.entries()[0].what else {
            panic!("it is a call");
        };
        assert_eq!(call.images, files);
        let other = ProjectId(project.0 + 1);
        for (project, file) in [(other, &*files[0]), (project, "../images/1/a.png")] {
            let read = images::read_seen(&server.paths, project, file);
            assert_eq!(read, Err(Problem::Gone));
        }
    }

    #[test]
    fn other_data_and_images_of_the_user_are_not_kept() {
        let temp = tempfile::tempdir().unwrap();
        let (server, project) = setup(temp.path());
        let (id, run) = start(&server, project);
        let attached = images::directory(&server.paths, project).join("a.png");
        let large = [PNG, &vec![0; MAX_BYTES as usize]].concat();
        // The last one has the same content as an image of the user.
        let same = format!("{:x}.gif", Sha256::digest(b"GIF89a"));
        images::write(&attached.with_file_name(same), b"GIF89a").unwrap();
        for (path, bytes) in [
            ("/tmp/a.png", &b"a text"[..]),
            ("/tmp/a.png", &large),
            (attached.to_str().unwrap(), PNG),
            ("/tmp/a.png", b"GIF89a"),
        ] {
            let named = open(&server, Owner::Assignment(id), run, project, path, bytes);
            assert!(named.is_empty());
        }
        assert!(!server.paths.seen_images().exists());
    }

    #[test]
    fn the_limits_remove_the_oldest_and_unfinished_work_goes_last() {
        let temp = tempfile::tempdir().unwrap();
        let (server, project) = setup(temp.path());
        let (_, open_run) = start(&server, project);
        let (done, done_run) = start(&server, project);
        let mut state = server.state();
        let end = state
            .store
            .end_run(done_run, &RunEnd::Cancelled, None, None);
        end.unwrap();
        assert!(state.store.assignment(done).is_ok());
        let directory = images::seen_directory(&server.paths, project);
        for (run, file, at) in [
            (open_run, "open-old", 0),
            (done_run, "done-old", 0),
            (done_run, "done-1", 100),
            (done_run, "done-2", 101),
            (open_run, "open-new", 102),
        ] {
            let entry = EntryId {
                run: run.0,
                number: at as u32,
            };
            images::write(&directory.join(file), PNG).unwrap();
            let added = state.store.add_seen_image(project, entry, file, 10, at);
            added.unwrap();
        }
        images::write(&directory.join("unknown"), PNG).unwrap();
        for (bytes, expected) in [
            (100, &["done-1", "done-2", "open-new", "open-old"][..]),
            (30, &["done-2", "open-new", "open-old"]),
            (10, &["open-new"]),
        ] {
            let limits = Limits { bytes, age: 50 };
            state.limit_seen(project, &limits, 120).unwrap();
            let files = fs::read_dir(&directory).unwrap();
            let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
            let mut files: Vec<_> = files.collect();
            files.sort();
            assert_eq!(files, expected);
        }
    }
}
