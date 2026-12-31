//! Lets connected agents recommend an answer to an open question, or a decision about an approach.
//! It is only for the user: nothing is settled, no agent is woken and no work starts.

use crate::reading::state_of;
use crate::server::State;
use crate::store::{About, AskedFilter};
use crate::{Error, Result, text};
use choreographer_core::asked::{AskedId, AskedState, Origin, StateFilter};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::Event;
use choreographer_core::recommended::Advice;

impl State {
    /// `agent` is the clean name. Returns what the agent is told.
    pub(crate) fn recommend(
        &mut self,
        project: ProjectId,
        agent: &str,
        id: AskedId,
        mut advice: Advice,
    ) -> Result<String> {
        let refused = |why: String| Error(format!("nothing was recommended: {why}"));
        let wanted = AskedFilter {
            origin: Some(id.origin()),
            state: StateFilter::All,
            ..AskedFilter::default()
        };
        let mut all = self.store.asked_in(project, wanted)?.into_iter();
        let asked = all.find(|asked| asked.id == id).ok_or_else(|| {
            refused(format!(
                "this project has no {id}. read_questions shows what is open"
            ))
        })?;
        if asked.state != AskedState::Open {
            return Err(refused(format!(
                "{id} does not wait for a decision any more. It is {}. read_questions shows what \
                 is open now",
                state_of(&asked)
            )));
        }
        let clean = |text: &str| text::clean(text).trim().to_owned();
        advice.reason = clean(&advice.reason);
        advice.changes = clean(&advice.changes);
        for answer in &mut advice.answers {
            answer.own = clean(&answer.own);
        }
        let is_approach = id.origin() == Origin::Approach;
        advice.check(is_approach, &asked.parts).map_err(|why| {
            refused(format!(
                "{why}. read_questions with the state open shows {id} with its options"
            ))
        })?;
        self.store.recommend(id, agent, &advice)?;
        match &asked.about {
            About::Work(work) => self.assignment_updated(work.assignment)?,
            About::Idea { id: idea, .. } => {
                let questions = self.store.open_idea_questions(project, *idea)?;
                let idea = *idea;
                self.publish(project, Event::IdeaQuestionsChanged { idea, questions });
            }
            About::Nothing => {
                let questions = self.store.open_questions(project)?;
                self.publish(project, Event::QuestionsChanged { questions });
            }
        }
        Ok(format!(
            "The user sees your recommendation for {id} with your name. It settles nothing: {id} \
             is still {}. If you recommend something else for it, that replaces this one.",
            state_of(&asked)
        ))
    }
}

#[cfg(test)]
mod tests;
