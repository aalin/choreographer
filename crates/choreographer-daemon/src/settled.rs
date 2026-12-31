//! The list with the decisions of connected agents, for all clients together.

use crate::Result;
use crate::server::State;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{Event, Reply};
use choreographer_core::settled::{SettledId, SettledRead};

impl State {
    pub(crate) fn list_settled(
        &self,
        project: ProjectId,
        before: Option<SettledId>,
    ) -> Result<Reply> {
        let page = self.store.settled_by_connected(project, before)?;
        Ok(Reply::Settled(Box::new(page)))
    }

    pub(crate) fn mark_settled_read(
        &mut self,
        project: ProjectId,
        read: SettledRead,
    ) -> Result<Reply> {
        self.store.mark_settled_read(project, read)?;
        self.settled_changed(project)?;
        Ok(Reply::Done)
    }

    /// Tells the clients that the list has changed. Call it also after a connected agent has
    /// settled something.
    pub(crate) fn settled_changed(&self, project: ProjectId) -> Result<()> {
        let unread = self.store.unread_settled(project)?;
        self.publish(project, Event::SettledChanged { unread });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::{connect, state};
    use crate::store::By;
    use choreographer_core::protocol::{Command, ServerMessage};
    use choreographer_core::question::{Answer, Part, QuestionId};

    #[test]
    fn all_clients_hear_what_was_read() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap().id;
        let received = connect(&mut state, project);
        for _ in 0..2 {
            let parts = [Part::new("Which one?", &["left"])];
            let asked = QuestionId(state.store.ask_user(project, &parts).unwrap().id);
            let by = By::Connected {
                name: "Codex",
                reason: "Faster",
            };
            let answer = [Answer::option(1)];
            let store = &mut state.store;
            store.answer_planner(project, asked, &answer, by).unwrap();
        }
        let path = temp.path().to_owned();
        let list = Command::ListSettled {
            path: path.clone(),
            before: None,
        };
        let Reply::Settled(page) = state.execute(1, list).unwrap() else {
            panic!("unexpected reply");
        };
        assert_eq!((page.entries.len(), page.unread), (2, 2));
        let read = SettledRead::One(page.entries[1].id);
        let mark = Command::MarkSettledRead { path, read };
        assert_eq!(state.execute(1, mark).unwrap(), Reply::Done);
        let events: Vec<_> = received.try_iter().collect();
        let event = Event::SettledChanged { unread: 1 };
        assert_eq!(events, [ServerMessage::Event(Box::new(event))]);
    }
}
