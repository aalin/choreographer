//! What clients do with ideas, and what they hear about them.

use crate::Result;
use crate::server::State;
use choreographer_core::idea::IdeaId;
use choreographer_core::image::NewImage;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{ChatMessage, Event, Reply};
use choreographer_core::question::{Answer, QuestionId};

impl State {
    pub(crate) fn start_idea(
        &mut self,
        project: ProjectId,
        text: &str,
        images: &[NewImage],
    ) -> Result<Reply> {
        let images = self.keep_images(project, images)?;
        let id = self.store.start_idea(project, text, &images)?;
        self.idea_changed(project, id)?;
        self.read_idea(project, id)
    }

    pub(crate) fn read_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        Ok(Reply::Idea(Box::new(self.store.idea(project, id)?)))
    }

    pub(crate) fn tell_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        text: &str,
        images: &[NewImage],
    ) -> Result<Reply> {
        let images = self.keep_images(project, images)?;
        // If the idea refuses the message, nothing needs the images that were just stored.
        self.has_old_images |= !images.is_empty();
        let message = self.store.tell_idea(project, id, text, &images)?;
        self.publish(project, Event::IdeaMessage { idea: id, message });
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    pub(crate) fn answer_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
        answers: &[Answer],
    ) -> Result<Reply> {
        let message = self.store.answer_idea(project, id, question, answers)?;
        self.idea_questions_changed(project, id, message)
    }

    pub(crate) fn dismiss_in_idea(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        question: QuestionId,
    ) -> Result<Reply> {
        let message = self.store.dismiss_in_idea(project, id, question)?;
        self.idea_questions_changed(project, id, message)
    }

    pub(crate) fn close_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        self.store.close_idea(project, id)?;
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    pub(crate) fn reopen_idea(&mut self, project: ProjectId, id: IdeaId) -> Result<Reply> {
        self.store.reopen_idea(project, id)?;
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Tells the clients that a message asked something, or closed a question.
    fn idea_questions_changed(
        &mut self,
        project: ProjectId,
        id: IdeaId,
        message: ChatMessage,
    ) -> Result<Reply> {
        self.publish(project, Event::IdeaMessage { idea: id, message });
        let questions = self.store.open_idea_questions(project, id)?;
        let event = Event::IdeaQuestionsChanged {
            idea: id,
            questions,
        };
        self.publish(project, event);
        self.idea_changed(project, id)?;
        Ok(Reply::Done)
    }

    /// Tells the clients the short form of an idea. Every change of an idea ends with this.
    fn idea_changed(&mut self, project: ProjectId, id: IdeaId) -> Result<()> {
        let idea = self.store.idea_summary(project, id)?;
        self.publish(project, Event::IdeaChanged { idea });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::{connect, state};
    use choreographer_core::protocol::{Command, ServerMessage};
    use choreographer_core::question::Part;

    #[test]
    fn a_client_hears_of_every_change_of_an_idea() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let received = connect(&mut state, project);
        let path = temp.path().to_owned();
        let start = Command::StartIdea {
            path: path.clone(),
            text: "Offline mode".into(),
            images: Vec::new(),
        };
        let Reply::Idea(idea) = state.execute(1, start).unwrap() else {
            panic!("unexpected reply");
        };
        let id = idea.summary.id;
        let parts = [Part::new("Which one?", &["left"])];
        let asked = state.store.ask_in_idea(project, id, &parts).unwrap();
        let answer = Command::AnswerIdea {
            path: path.clone(),
            idea: id,
            question: QuestionId(asked.id),
            answers: vec![Answer::option(1)],
        };
        state.execute(1, answer).unwrap();
        state
            .execute(1, Command::CloseIdea { path, idea: id })
            .unwrap();

        let events = received.try_iter().map(|message| match message {
            ServerMessage::Event(event) => match *event {
                Event::IdeaChanged { idea } => format!("{:?}", idea.state),
                Event::IdeaMessage { message, .. } => message.text,
                Event::IdeaQuestionsChanged { questions, .. } => {
                    format!("{} open", questions.len())
                }
                other => panic!("unexpected event: {other:?}"),
            },
            other => panic!("unexpected message: {other:?}"),
        });
        let events: Vec<_> = events.collect();
        assert_eq!(events, ["Open", "left", "0 open", "Open", "Closed"]);
    }
}
