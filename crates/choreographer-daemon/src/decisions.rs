//! Tells agents what was decided about the ideas that tasks come from. It is read anew each time, so
//! it is never an old copy.

use crate::Result;
use crate::agent::Role;
use crate::store::Store;
use choreographer_core::graph::{Author, Task};
use choreographer_core::idea::{Decision, IdeaId};
use choreographer_core::project::ProjectId;
use choreographer_core::settled::SettledBy;
use serde_json::{Value, json};

/// What is known about one idea.
pub(crate) struct Decided {
    idea: IdeaId,
    title: String,
    /// With the connected agent or the architect that decided, if it was one of them.
    decisions: Vec<(Decision, Option<SettledBy>)>,
}

/// The ideas of these tasks, each of them once.
pub(crate) fn of(store: &Store, project: ProjectId, tasks: &[&Task]) -> Result<Vec<Decided>> {
    let mut found: Vec<Decided> = Vec::new();
    for idea in tasks.iter().filter_map(|task| task.idea) {
        if found.iter().all(|known| known.idea != idea) {
            let decisions = store.idea_decisions(project, idea)?.into_iter();
            let decisions = decisions.map(|decision| {
                let other = store.other_decider(&decision)?;
                Ok((decision, other))
            });
            found.push(Decided {
                idea,
                title: store.idea_summary(project, idea)?.title,
                decisions: decisions.collect::<Result<_>>()?,
            });
        }
    }
    Ok(found)
}

impl Decided {
    pub(crate) fn to_json(&self) -> Value {
        let decisions = self.decisions.iter().map(|(decision, other)| {
            let by = match (other, Who::of(decision, other.as_ref())) {
                (Some(by), _) => by.to_string(),
                (None, Who::User) => "user".into(),
                (None, _) => "agent".into(),
            };
            let mut shown = json!({ "text": decision.text, "decided_by": by });
            if let Some(SettledBy::Architect { reason }) = other {
                shown["reason"] = json!(reason);
            }
            shown
        });
        let decisions: Vec<_> = decisions.collect();
        json!({ "id": self.idea, "title": self.title, "decisions": decisions })
    }

    /// Only how many decisions there are, and how to read them.
    pub(crate) fn in_short(&self) -> Value {
        let decisions = match self.decisions.len() {
            0 => "none".into(),
            count => format!("{count}, which read_task returns with decisions: true"),
        };
        json!({ "id": self.idea, "title": self.title, "decisions": decisions })
    }
}

/// What a worker or a reviewing agent reads. Nothing if nothing was decided.
pub(crate) fn told(ideas: &[Decided], role: Role) -> Option<String> {
    let (of_user, of_architect, of_connected, of_agent) = match role {
        Role::Reviewer => (
            "The user decided this. Request changes if the work goes against it:",
            "The architect decided this, because the user left it to the architect. It counts like a \
             decision of the user: request changes if the work goes against it:",
            "Agents that the user connected decided this, and not the user. Work that differs \
             needs a good reason in the report:",
            "An agent decided this, because the user left it to the agent. Work that differs \
             needs a good reason in the report:",
        ),
        _ => (
            "The user decided this. Do not change it. If you cannot follow it, ask:",
            "The architect decided this, because the user left it to the architect. It counts like a \
             decision of the user. Do not change it. If you cannot follow it, ask:",
            "Agents that the user connected decided this, and not the user. Follow it, too. If \
             you have a good reason to differ, say so in your report:",
            "An agent decided this, because the user left it to the agent. Follow it, too. If you \
             have a good reason to differ, say so in your report:",
        ),
    };
    let ideas = ideas.iter().filter(|idea| !idea.decisions.is_empty());
    let texts = ideas.map(|idea| {
        let mut parts = vec![
            format!("# Decisions about the idea \"{}\"", idea.title),
            "The user discussed this idea before the work was planned. The decisions concern the \
             whole idea, and not only this task."
                .into(),
        ];
        for (heading, wanted) in [
            (of_user, Who::User),
            (of_architect, Who::Architect),
            (of_connected, Who::Connected),
            (of_agent, Who::Agent),
        ] {
            let decisions = idea.decisions.iter();
            let decisions = decisions.filter(|(one, by)| Who::of(one, by.as_ref()) == wanted);
            // All lines have to stay in their item of the list.
            let lines = decisions.map(|(one, _)| format!("- {}", one.text.replace('\n', "\n  ")));
            let lines: Vec<_> = lines.collect();
            if !lines.is_empty() {
                parts.push(format!("{heading}\n\n{}", lines.join("\n")));
            }
        }
        parts.join("\n\n")
    });
    let texts: Vec<_> = texts.collect();
    (!texts.is_empty()).then(|| texts.join("\n\n"))
}

#[derive(PartialEq)]
enum Who {
    User,
    Architect,
    Connected,
    Agent,
}

impl Who {
    fn of(decision: &Decision, other: Option<&SettledBy>) -> Self {
        match (other, decision.by) {
            (Some(SettledBy::Architect { .. }), _) => Self::Architect,
            (Some(_), _) => Self::Connected,
            (None, Author::User) => Self::User,
            (None, Author::Planner | Author::Mcp) => Self::Agent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::idea::DecisionId;

    #[test]
    fn a_reviewer_reads_the_decisions_of_each_idea_and_nothing_of_an_idea_without_any() {
        let decided = |idea, by: Option<Author>| Decided {
            idea: IdeaId(idea),
            title: format!("Idea {idea}"),
            decisions: by
                .map(|by| {
                    let decision = Decision {
                        id: DecisionId(1),
                        text: "First\nsecond".into(),
                        by,
                        question: None,
                    };
                    (decision, None)
                })
                .into_iter()
                .collect(),
        };
        let ideas = [
            decided(1, Some(Author::User)),
            decided(2, None),
            decided(3, Some(Author::Planner)),
        ];
        let text = told(&ideas, Role::Reviewer).unwrap();
        let (one, three) = text
            .split_once("# Decisions about the idea \"Idea 3\"")
            .unwrap();
        assert!(
            one.contains("\"Idea 1\"") && !text.contains("Idea 2"),
            "{text}"
        );
        assert!(one.contains("Request changes") && one.contains("- First\n  second"));
        assert!(three.contains("An agent decided this") && !three.contains("The user decided"));
        assert_eq!(told(&ideas[1..2], Role::Reviewer), None);
    }
}
