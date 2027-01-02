//! Images that the user adds to a message or a task, and removes again.

use super::{Action, App, View};
use crate::arrival::{Arrived, NOTHING, may_be_paths, too_many};
use crate::form::{Form, Purpose};
use crate::links::LinkedImage;
use crate::panes::Pane;
use crate::previews::Source;
use choreographer_client::images::{Draft, Problem};
use choreographer_core::graph::{Progress, TaskId};
use choreographer_core::idea::IdeaId;
use choreographer_core::image::{ImageId, MAX_IMAGES};
use choreographer_core::protocol::Command;
use choreographer_texts::tui as texts;
use std::path::PathBuf;

/// What an image is added to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The message to the planner.
    Message,
    /// The message about an idea, or the one that begins a new one.
    Idea(Option<IdeaId>),
    Task(TaskId),
}

impl App {
    /// Where an image would go now. A text box for something else takes none.
    pub fn image_place(&self) -> Option<Place> {
        if self.confirming.is_some()
            || self.help.is_open()
            || self.ready.is_some()
            || self.find.is_some()
        {
            return None;
        }
        if let Some(form) = &self.form {
            return match form.purpose {
                Purpose::Message => Some(Place::Message),
                Purpose::Idea(idea) => Some(Place::Idea(idea)),
                _ => None,
            };
        }
        if self.ideas.is_open() {
            let idea = Place::Idea(self.ideas.chosen_id());
            return self.can_write().then_some(idea);
        }
        // The user has to see the images of the task.
        let shows_task = self.shows_details() && self.view() == View::Instructions;
        let task = self.selected_id().filter(|task| {
            let is_known = self.plan.graph.task(*task).is_some();
            shows_task && is_known && self.panes.focused() != Pane::Planner
        });
        Some(task.map_or(Place::Message, Place::Task))
    }

    pub(super) fn paste(&mut self, text: String) -> Vec<Action> {
        if let Some(place) = self.image_place() {
            // Terminals can only paste text. So nothing arrives if there is an image.
            if text.is_empty() {
                return vec![Action::ReadClipboard(place)];
            }
            if may_be_paths(&text) {
                return vec![Action::AddFiles { place, text }];
            }
        }
        self.paste_text(&text);
        Vec::new()
    }

    pub(super) fn paste_text(&mut self, text: &str) {
        // A question is open, and the text is no answer to it.
        let form = self.form.as_mut().filter(|_| self.confirming.is_none());
        if let Some(form) = form {
            form.insert(text);
        }
    }

    pub(super) fn arrived(&mut self, place: Place, arrived: Arrived) -> Vec<Action> {
        let Arrived { images, problem } = arrived;
        match problem {
            Some(problem) if problem == NOTHING => self.copied = Some(problem),
            Some(problem) => self.notice = Some(problem),
            None => {}
        }
        if images.is_empty() {
            return Vec::new();
        }
        let task = match place {
            Place::Task(task) => task,
            Place::Message | Place::Idea(_) => {
                self.add_to_message(place, images);
                return Vec::new();
            }
        };
        let mut states = self.plan.states.iter();
        let progress = states.find(|state| state.task == task).map(|s| s.progress);
        if progress == Some(Progress::Satisfied) {
            self.notice = Some(texts::notices::IMAGE_FOR_DONE_TASK.into());
            return Vec::new();
        }
        let add = images.iter().map(|image| image.to_send()).collect();
        let sent = self.send(|path| Command::ChangeImages {
            path,
            task,
            add,
            remove: Vec::new(),
        });
        if !sent.is_empty() {
            // The daemon copies them later, and removes these files when this TUI has ended.
            images.iter().for_each(|image| image.keep());
            let later = match progress {
                Some(Progress::Assigned | Progress::Finished) => {
                    ". Its worker gets it with its next turn"
                }
                _ => "",
            };
            self.copied = Some(format!("Added to task {}{later}", task.0));
        }
        sent
    }

    pub(super) fn add_to_message(&mut self, place: Place, images: Vec<Draft>) {
        let purpose = match place {
            Place::Idea(idea) => Purpose::Idea(idea),
            _ => Purpose::Message,
        };
        let is_message = |form: &Form| form.purpose == purpose;
        // The conversation can be another one by now.
        let is_shown = self.message_purpose() == purpose && self.can_write();
        if self.form.is_none() && self.confirming.is_none() && is_shown {
            self.open_form(purpose.clone());
        }
        let open = self.form.as_mut().filter(|form| is_message(form));
        let form = match open {
            Some(form) => form,
            // The clipboard was slow, and the user writes something else by now.
            None => {
                let index = self.drafts.iter().position(is_message);
                let index = index.unwrap_or_else(|| {
                    self.drafts.push(Form::new(purpose.clone(), ""));
                    self.drafts.len() - 1
                });
                &mut self.drafts[index]
            }
        };
        form.images.extend(images);
        if form.images.len() > MAX_IMAGES {
            form.images.truncate(MAX_IMAGES);
            self.notice = Some(too_many());
        }
    }

    /// Removes an image from the message that the user writes.
    pub(super) fn remove_draft(&mut self, index: usize) {
        if let Some(form) = &mut self.form
            && index < form.images.len()
        {
            form.images.remove(index);
        }
    }

    pub(super) fn remove_image(&mut self, task: TaskId, image: ImageId) -> Vec<Action> {
        self.send(|path| Command::ChangeImages {
            path,
            task,
            add: Vec::new(),
            remove: vec![image],
        })
    }

    /// Opens an image in the program of the system.
    pub(super) fn open_image(&mut self, image: &LinkedImage) -> Vec<Action> {
        let path = self.previews.path_of(&image.source);
        if path.is_none() && matches!(image.source, Source::Seen(_)) {
            self.previews.is_missing(&image.source);
            self.notice = Some(Problem::Gone.explain(&image.name));
            return Vec::new();
        }
        self.open_file(path, image.name.clone())
    }

    /// Opens an image of the message that the user writes. The text box stays as it is.
    pub(super) fn open_draft(&mut self, index: usize) -> Vec<Action> {
        let form = self.form.as_ref();
        let Some(image) = form.and_then(|form| form.images.get(index)) else {
            return Vec::new();
        };
        let path = image.path().to_owned();
        let name = image.name().to_owned();
        self.open_file(path.is_file().then_some(path), name)
    }

    fn open_file(&mut self, path: Option<PathBuf>, name: String) -> Vec<Action> {
        if let Some(path) = path {
            return vec![Action::OpenImage { path, name }];
        }
        self.notice = Some(format!("The file of {name} is not there any more"));
        Vec::new()
    }

    /// Leaves the images of messages on their way to the daemon, because this TUI ends.
    pub fn keep_sent(&self) {
        let waiting = self.talks().flat_map(|talk| &talk.sent);
        let waiting = waiting.filter(|sent| sent.problem.is_none());
        for image in waiting.flat_map(|sent| &sent.images) {
            image.keep();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{opened, planned_work, press, respond};
    use crate::app::{Message, Selection};
    use crate::arrival::temporary;
    use crate::view::tests::{click, sized};
    use choreographer_client::images::Drafts;
    use choreographer_core::assignment::AssignmentState;
    use choreographer_core::image::Image;
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Reply;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn draft(drafts: &Drafts, name: &str) -> Draft {
        drafts.add(&(b"GIF89a".to_vec(), "gif"), name).unwrap()
    }

    fn add(app: &mut App, place: Place, images: Vec<Draft>) -> Vec<Action> {
        let problem = None;
        app.update(Message::Images(place, Arrived { images, problem }))
    }

    fn names(app: &App) -> Vec<&str> {
        let form = app.form.as_ref().unwrap();
        form.images.iter().map(Draft::name).collect()
    }

    #[test]
    fn a_message_keeps_its_images_until_it_has_arrived() {
        let (_temp, _, drafts) = temporary();
        let mut app = opened(ProjectState::Active, &[]);
        let text = "/a/b.png".to_owned();
        let actions = app.update(Message::Paste(text.clone()));
        let place = Place::Message;
        assert_eq!(actions, [Action::AddFiles { place, text }]);
        let images = ["a.png", "b.png", "c.png"].map(|name| draft(&drafts, name));
        let paths = images.each_ref().map(|image| image.to_send().path);
        add(&mut app, place, images.to_vec());
        drop(images);
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("[image 1: a.png \u{2717}]"), "{shown}");

        click(&mut app, "[image 1: a.png");
        assert_eq!(names(&app), ["b.png", "c.png"]);
        app.update(Message::Written(Ok(String::new())));
        assert_eq!(names(&app), ["b.png", "c.png"]);
        app.update(Message::Key(KeyCode::Backspace.into()));
        assert_eq!(names(&app), ["b.png"]);
        assert!(!paths[0].exists() && paths[1].exists() && !paths[2].exists());
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.has_unsent());

        press(&mut app, 'm');
        let sent = app.update(Message::Key(KeyCode::Enter.into()));
        let [Action::Send(Command::Tell { text, images, .. })] = &sent[..] else {
            panic!("{sent:?}");
        };
        assert_eq!((text.as_str(), &images[0].path), ("", &paths[1]));
        app.requested(Some(5));
        assert!(sized(&app, 120, 40).contains("[image: b.png]"));
        let message = "disk full".to_owned();
        respond(&mut app, 5, Reply::Error { message });
        press(&mut app, 'm');
        assert_eq!(names(&app), ["b.png"]);

        let control = |key| KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL);
        app.update(Message::Key(control('u')));
        assert!(!paths[1].exists());
        let read = [Action::ReadClipboard(place)];
        assert_eq!(app.update(Message::Key(control('v'))), read);
        assert_eq!(app.update(Message::Paste(String::new())), read);
    }

    #[test]
    fn images_of_a_task_are_added_and_removed_in_its_instructions() {
        let (_temp, _, drafts) = temporary();
        let mut app = planned_work(&[AssignmentState::Running]);
        let task = app.plan.graph.tasks[0].id;
        app.update(Message::Connected);
        app.select(Selection::Task(task));
        app.panes.focus(Pane::Details);
        app.show_view(View::Instructions);
        let place = Place::Task(task);
        assert_eq!(app.image_place(), Some(place));

        let image = draft(&drafts, "shot.png");
        let path = image.to_send().path;
        let actions = add(&mut app, place, vec![image]);
        let is_added = |action: &Action| matches!(action, Action::Send(Command::ChangeImages { add, .. }) if add[0].path == path);
        assert!(actions.iter().any(is_added), "{actions:?}");
        assert!(path.exists(), "the daemon still has to copy it");
        let said = app.copied.clone().unwrap();
        assert!(said.ends_with("with its next turn"), "{said}");

        app.plan.graph.tasks[0].images.push(Image {
            id: ImageId(7),
            name: "shot.png".into(),
            file: "x.png".into(),
        });
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("[image 7: shot.png]"), "{shown}");
        press(&mut app, '[');
        assert!(app.related_row().is_some());
        while app.confirming.is_none() {
            press(&mut app, ']');
            sized(&app, 120, 40);
            if app.related_row() == Some(crate::app::related::Row::Image(ImageId(7))) {
                press(&mut app, 'x');
            }
        }
        assert!(sized(&app, 120, 40).contains("Remove shot.png"));
        let actions = press(&mut app, 'y');
        let is_removed = |action: &Action| {
            matches!(action, Action::Send(Command::ChangeImages { remove, .. })
                if remove[..] == [ImageId(7)])
        };
        assert!(actions.iter().any(is_removed), "{actions:?}");
    }
}
