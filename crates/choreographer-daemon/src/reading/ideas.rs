//! The ideas of a project, for connected agents.

use super::asked::entry;
use super::drafts::{Names, compare, sizes};
use super::{Answer, TITLE, short};
use crate::planner::date;
use crate::server::State;
use crate::store::{About, AskedFilter, DraftRevision, StoredProject};
use crate::{Result, images, text};
use choreographer_core::asked::{AskedId, Origin, StateFilter};
use choreographer_core::graph::{Author, Graph};
use choreographer_core::idea::{Decision, Idea, IdeaId, IdeaState, IdeaSummary};
use choreographer_core::image::Image;
use choreographer_core::known::Known;
use choreographer_core::protocol::{ChatMessage, Speaker};
use choreographer_core::question::QuestionId;
use choreographer_core::queue::Queue;
use choreographer_core::spent::words::counted;
use choreographer_core::state;

impl State {
    pub(super) fn list_ideas(
        &self,
        project: &StoredProject,
        wanted: Option<IdeaState>,
    ) -> Result<Answer> {
        let mut ideas = self.store.ideas(project.id)?;
        ideas.retain(|idea| wanted.is_none_or(|state| idea.state == state));
        let which = wanted.map_or("", name_of);
        let space = if which.is_empty() { "" } else { " " };
        let head = match ideas.len() {
            0 => format!("There are no {which}{space}ideas in this project."),
            count => format!("Found {count} {which}{space}ideas, the newest first."),
        };
        let entries: Vec<_> = ideas.iter().rev().map(summary).collect();
        Ok(Answer {
            head,
            body: text::clean(&entries.join("\n\n")),
        })
    }

    pub(super) fn whole_idea(
        &mut self,
        project: &StoredProject,
        id: IdeaId,
        has_conversation: bool,
    ) -> Result<Answer> {
        let idea = self.store.idea(project.id, id)?;
        let mut messages = idea.messages.iter();
        let proposal = messages.find(|message| message.speaker == Speaker::User);
        let proposal = proposal.map_or("", |message| &message.text);
        let mut parts = vec![
            section("What the user proposed", proposal, "It has no text."),
            section("Images", &self.images_of(project, &idea), "None."),
            section("Draft", &self.draft_of(project, &idea)?, "None."),
            section("Decisions", &self.decisions_of(&idea)?, "None yet."),
            section("Questions", &self.questions_of(project, id)?, "None yet."),
            section(
                "Tasks that came from this idea",
                &self.tasks_from(project, id)?,
                "None is in the plan.",
            ),
        ];
        parts.push(match has_conversation {
            true => {
                let messages: Vec<_> = idea.messages.iter().map(message).collect();
                section("Conversation", &messages.join("\n\n"), "None.")
            }
            false => format!(
                "The conversation is left out. It has {} messages. To read them, call it with \
                 conversation: true",
                idea.messages.len()
            ),
        });
        Ok(Answer {
            head: text::clean(&summary(&idea.summary)),
            body: text::clean(&parts.join("\n\n")),
        })
    }

    /// The images of all messages, each of them once.
    fn images_of(&self, project: &StoredProject, idea: &Idea) -> String {
        let mut found: Vec<Image> = Vec::new();
        for image in idea.messages.iter().flat_map(|message| &message.images) {
            if !found.contains(image) {
                found.push(image.clone());
            }
        }
        images::list(&self.paths, project.id, &found)
    }

    fn draft_of(&mut self, project: &StoredProject, idea: &Idea) -> Result<String> {
        let id = idea.summary.id;
        let (_, graph) = self.store.graph(project.id)?;
        let mut parts = Vec::new();
        match self.store.current_draft(project.id, id)? {
            None => parts.push("There is no draft.".into()),
            Some(newest) => {
                let number = newest.number;
                let made = made(&newest);
                parts.push(match (newest.planned_at, newest.edits.is_empty()) {
                    (Some(_), _) => format!(
                        "There is no draft that waits. The newest one was revision {number}, made \
                         {made}, and became tasks:"
                    ),
                    (None, true) => {
                        format!("There is no draft. Revision {number}, made {made}, removed it.")
                    }
                    (None, false) => {
                        let fits = match &idea.draft.misfit {
                            None => "It fits the plan as it is now.".into(),
                            Some(why) => format!("It does not fit the plan any more: {why}"),
                        };
                        format!("Revision {number}, made {made}. {fits}")
                    }
                });
                parts.extend(edits(&newest, &graph));
            }
        }
        let planned = self.store.planned_drafts(project.id, id)?;
        if !planned.is_empty() {
            let planned = planned.iter();
            let planned: Vec<_> = planned
                .map(|(number, at)| format!("revision {number} at {}", date(*at)))
                .collect();
            parts.push(format!(
                "The user put into the plan: {}",
                planned.join(", ")
            ));
        }
        parts.extend(self.lost_drafts(project, &idea.summary)?.map(String::from));
        Ok(parts.join("\n\n"))
    }

    /// Says that earlier drafts can be lost, if they can.
    fn lost_drafts(
        &self,
        project: &StoredProject,
        idea: &IdeaSummary,
    ) -> Result<Option<&'static str>> {
        if !self.store.may_lack_drafts(project.id, idea.id)? {
            return Ok(None);
        }
        let has_planned = !self.store.planned_drafts(project.id, idea.id)?.is_empty();
        Ok(Some(match idea.was_planned && !has_planned {
            true => {
                "The draft that became tasks was not kept, because this was before Choreographer \
                 kept all revisions. It cannot be restored."
            }
            false => {
                "The idea is from before Choreographer kept all revisions. Drafts that were \
                 replaced, removed or accepted then are lost, and have no number."
            }
        }))
    }

    /// The name of an idea, and whether earlier drafts can be lost.
    fn head_of_drafts(&self, project: &StoredProject, idea: &IdeaSummary) -> Result<String> {
        let mut head = format!("Idea {}: {}", idea.id.0, short(&idea.title, TITLE));
        if let Some(lost) = self.lost_drafts(project, idea)? {
            head += &format!("\n{lost}");
        }
        Ok(head)
    }

    /// All revisions of a draft in short form, or one of them in full.
    pub(super) fn idea_history(
        &self,
        project: &StoredProject,
        id: IdeaId,
        wanted: Option<i64>,
    ) -> Result<Answer> {
        let idea = self.store.idea_summary(project.id, id)?;
        let mut head = self.head_of_drafts(project, &idea)?;
        let body = match wanted {
            Some(number) => {
                let found = self.store.draft_revision(project.id, id, number)?;
                head += &format!("\n{}", revision(&found));
                let (_, graph) = self.store.graph(project.id)?;
                edits(&found, &graph).join("\n\n")
            }
            None => {
                let all = self.store.draft_revisions(project.id, id)?;
                head += &match all.len() {
                    0 => "\nIt has no revisions of a draft.".into(),
                    count => format!(
                        "\nIts draft has {}, the newest first.",
                        counted(count, "revision")
                    ),
                };
                let lines: Vec<_> = all
                    .iter()
                    .map(|one| format!("- {}", revision(one)))
                    .collect();
                lines.join("\n")
            }
        };
        Ok(Answer {
            head: text::clean(&head),
            body: text::clean(&body),
        })
    }

    /// What changed between two revisions of a draft. Without numbers, these are the newest and the
    /// one before.
    pub(super) fn compared_revisions(
        &self,
        project: &StoredProject,
        id: IdeaId,
        from: Option<i64>,
        to: Option<i64>,
    ) -> Result<Answer> {
        let idea = self.store.idea_summary(project.id, id)?;
        let head = self.head_of_drafts(project, &idea)?;
        let newest = self.store.current_draft(project.id, id)?;
        let newest = newest.map_or(0, |newest| newest.number);
        let to = to.unwrap_or(newest);
        let from = from.unwrap_or(to - 1);
        let nothing = match newest {
            0 => Some("The idea has no revisions of a draft, so there is nothing to compare."),
            1 => Some("The draft has only one revision, so there is nothing to compare it with."),
            _ if (from, to) == (0, 1) => Some("Revision 1 is the first, so none is before it."),
            _ => None,
        };
        if let Some(nothing) = nothing {
            return Ok(Answer {
                head: text::clean(&head),
                body: nothing.into(),
            });
        }
        let from = self.store.draft_revision(project.id, id, from)?;
        let to = self.store.draft_revision(project.id, id, to)?;
        let (_, graph) = self.store.graph(project.id)?;
        let changes = compare(&from.edits, &to.edits, &graph);
        let body = match changes.is_empty() {
            true => "Both revisions are equal: nothing changed.".into(),
            false => changes.join("\n\n"),
        };
        let head = format!("{head}\nFrom: {}\nTo: {}", revision(&from), revision(&to));
        Ok(Answer {
            head: text::clean(&head),
            body: text::clean(&body),
        })
    }

    fn decisions_of(&self, idea: &Idea) -> Result<String> {
        let mut lines = Vec::new();
        for decision in &idea.decisions {
            let Decision {
                id,
                text,
                by,
                question,
            } = decision;
            let by = match (self.store.connected_decider(decision)?, by) {
                (Some(by), _) => by.to_string(),
                (None, Author::User) => "the user".into(),
                (None, Author::Planner | Author::Mcp) => {
                    "the agent of the idea, because the user left it to the agent".into()
                }
            };
            let mut line = format!("- Decision {}, by {by}", id.0);
            if let Some(question) = question {
                line += &format!(". It follows from {}", AskedId::Idea(*question));
                if let Some(by) = self.store.who_answered_idea(*question)? {
                    line += &format!(", answered by {by}");
                }
            }
            lines.push(format!("{line}:\n  {}", text.replace('\n', "\n  ")));
        }
        Ok(lines.join("\n"))
    }

    fn questions_of(&self, project: &StoredProject, id: IdeaId) -> Result<String> {
        let wanted = AskedFilter {
            origin: Some(Origin::Idea),
            state: StateFilter::All,
            task: None,
        };
        let mut asked = self.store.asked_in(project.id, wanted)?;
        asked.retain(|asked| matches!(asked.about, About::Idea { id: of, .. } if of == id));
        let entries: Vec<_> = asked.iter().map(entry).collect();
        Ok(entries.join("\n\n"))
    }

    fn tasks_from(&mut self, project: &StoredProject, id: IdeaId) -> Result<String> {
        let view = self.view(project)?;
        let plan = self.plan(project.id)?;
        let assignments = self.store.assignments(project.id)?.into_iter();
        let assignments: Vec<_> = assignments.map(|work| work.shown).collect();
        let known = Known {
            project: Some(&view),
            plan: &plan,
            assignments: &assignments,
        };
        let queue = Queue::new(known);
        let tasks = plan.graph.tasks.iter().filter(|task| task.idea == Some(id));
        let lines = tasks.map(|task| {
            let now = plan.states.iter().find(|now| now.task == task.id);
            let now = now.map(|now| state::of_task(known, &queue, task, now).words());
            let title = short(&task.title, TITLE);
            let now = now.map(|now| format!(": {}", short(&now, TITLE)));
            format!(
                "- Task {} \"{title}\"{}",
                task.id.0,
                now.unwrap_or_default()
            )
        });
        Ok(lines.collect::<Vec<_>>().join("\n"))
    }
}

fn section(title: &str, body: &str, empty: &str) -> String {
    let body = if body.is_empty() { empty } else { body };
    format!("# {title}\n\n{body}")
}

fn name_of(state: IdeaState) -> &'static str {
    match state {
        IdeaState::Open => "open",
        IdeaState::Planned => "planned",
        IdeaState::Closed => "closed",
    }
}

fn summary(idea: &IdeaSummary) -> String {
    let yes = |is_so| if is_so { "yes" } else { "no" };
    // Nobody can answer the others, unless the user opens the idea again.
    let questions = if idea.is_open() {
        idea.open_questions
    } else {
        0
    };
    format!(
        "Idea {}: {}\nState: {}\nStarted: {}. Last change: {}\nOpen questions: {questions}. Has a \
         draft: {}. Became tasks: {}",
        idea.id.0,
        short(&idea.title, TITLE),
        name_of(idea.state),
        date(idea.created_at),
        date(idea.changed_at),
        yes(idea.has_draft),
        yes(idea.was_planned),
    )
}

/// When a revision was made, after "made".
fn made(revision: &DraftRevision) -> String {
    revision.at.map_or(
        "at a time that is not known, because it is from before revisions were kept".into(),
        date,
    )
}

/// The milestones and tasks of a draft, with the names of existing ones that they refer to.
fn edits(draft: &DraftRevision, graph: &Graph) -> Vec<String> {
    let names = Names(graph);
    let edits = draft.edits.iter();
    edits.map(|edit| names.whole("New", edit)).collect()
}

/// A revision in one line.
fn revision(one: &DraftRevision) -> String {
    let what = match sizes(&one.edits) {
        _ if one.edits.is_empty() => "It removed the draft".into(),
        (milestones, tasks) => format!(
            "It has {} and {}",
            counted(milestones, "milestone"),
            counted(tasks, "task")
        ),
    };
    let planned = one
        .planned_at
        .map(|at| format!(", and became tasks at {}", date(at)));
    format!(
        "Revision {}, made {}. {what}{}.",
        one.number,
        made(one),
        planned.unwrap_or_default()
    )
}

fn message(message: &ChatMessage) -> String {
    let who = match (message.speaker, &message.settled_by) {
        (_, Some(by)) => by.capitalized(),
        (Speaker::User, None) => "The user".into(),
        (Speaker::Planner, None) => "The agent of the idea".into(),
        (Speaker::Architect, None) => "The architect, only advice".into(),
        (Speaker::Event, None) => "Event".into(),
        (Speaker::Mcp, None) => message.adviser().map_or_else(
            || "A connected agent (not the user)".into(),
            |by| by.capitalized(),
        ),
    };
    let mut head = format!("## {}, {who}", date(message.at));
    if message.for_architect {
        head += ", to the architect";
    }
    if !message.asks.is_empty() {
        head += &format!(", asks {}", AskedId::Idea(QuestionId(message.id)));
    }
    if let Some(question) = message.closes {
        head += &format!(", about {}", AskedId::Idea(question));
    }
    if let Some(revision) = message.revision {
        head += &format!(", about revision {revision} of the draft");
    }
    if message.is_unfinished {
        head += " (interrupted before the end)";
    }
    let mut parts = vec![head, message.text.clone()];
    if !message.images.is_empty() {
        let names = message.images.iter();
        let names: Vec<_> = names
            .map(|image| format!("image {} {:?}", image.id.0, image.name))
            .collect();
        parts.push(format!("With {}", names.join(", ")));
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::state;
    use crate::store::By;
    use choreographer_core::graph::Edit;
    use choreographer_core::question::{Answer as Chosen, Part};

    #[test]
    fn an_idea_is_read_whole_and_its_conversation_only_on_request() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap();
        let store = &mut state.store;
        let image = store.add_image(project.id, "map.png", "a.png").unwrap();
        let id = store
            .start_idea(project.id, "Trains\nwithout a net", &[image])
            .unwrap();
        store
            .say_in_idea(project.id, id, "Let us see", false)
            .unwrap();
        let parts = [Part::new("Which side?", &["left", "right"])];
        let ask = |state: &mut State| {
            let asked = state.store.ask_in_idea(project.id, id, &parts).unwrap();
            QuestionId(asked.id)
        };
        let (first, second) = (ask(&mut state), ask(&mut state));
        let by = By::Connected {
            name: "Codex",
            reason: "Shorter",
        };
        let store = &mut state.store;
        store
            .answer_idea(project.id, id, first, &[Chosen::option(1)], by)
            .unwrap();
        store
            .add_decision(project.id, id, "Go left", Author::Planner, Some(first))
            .unwrap();
        let draft = [Edit::AddTask {
            key: "rails".into(),
            milestone: None,
            title: "Lay rails".into(),
            description: "Of steel".into(),
            depends_on: Vec::new(),
        }];
        store.set_idea_draft(project.id, id, &draft).unwrap();

        let read = |state: &mut State, conversation| {
            let answer = state.whole_idea(&project, id, conversation).unwrap();
            answer.part(0).unwrap()
        };
        let text = read(&mut state, false);
        for expected in [
            "State: open".into(),
            "Trains\nwithout a net".into(),
            "\"map.png\": ".into(),
            "Revision 1, made 2".into(),
            "It fits the plan".into(),
            "## New task rails: Lay rails\n\nOf steel".into(),
            format!(
                "by the connected agent \"Codex\" (not the user). It follows from idea-{}, answered by the connected agent \"Codex\" (not the user):\n  Go left",
                first.0
            ),
            format!(
                "## idea-{}: a question in an idea\nState: answered",
                first.0
            ),
            format!("## idea-{}: a question in an idea\nState: open", second.0),
            "None is in the plan".into(),
            "conversation: true".into(),
        ] {
            assert!(text.contains(&expected), "{expected:?} is missing:\n{text}");
        }
        assert!(!text.contains("Let us see"), "{text}");
        let text = read(&mut state, true);
        assert!(text.contains("The agent of the idea\n\nLet us see"));

        state.store.plan_idea(project.id, id, &draft).unwrap();
        let text = read(&mut state, false);
        assert!(text.contains("- Task 1 \"Lay rails\": "), "{text}");
        assert!(text.contains("put into the plan: revision 1 at"), "{text}");

        let newer = state.store.start_idea(project.id, "Ships", &[]).unwrap();
        let list = |state: &State, project: &StoredProject, wanted| {
            let answer = state.list_ideas(project, wanted).unwrap();
            answer.part(0).unwrap()
        };
        let all = list(&state, &project, None);
        let at = |id: IdeaId| all.find(&format!("Idea {}: ", id.0)).unwrap();
        assert!(at(newer) < at(id), "{all}");
        let planned = list(&state, &project, Some(IdeaState::Planned));
        assert!(planned.contains("Found 1 planned ideas") && planned.contains("Trains"));

        let other = tempfile::tempdir().unwrap();
        let other = state.store.project_at(other.path()).unwrap();
        assert!(list(&state, &other, None).contains("There are no ideas"));
        let error = state.whole_idea(&other, id, false).err().unwrap().0;
        assert!(error.contains("no idea 1 in this project"), "{error}");
    }

    #[test]
    fn the_history_of_a_draft_is_read_and_compared() {
        let temp = tempfile::tempdir().unwrap();
        let (_, mut state) = state(temp.path());
        let project = state.store.project_at(temp.path()).unwrap();
        let id = state.store.start_idea(project.id, "Trains", &[]).unwrap();
        let compared = |state: &State, from, to| {
            let answer = state.compared_revisions(&project, id, from, to)?;
            answer.part(0)
        };
        let draft = [Edit::AddTask {
            key: "rails".into(),
            milestone: None,
            title: "Lay rails".into(),
            description: "Of steel".into(),
            depends_on: Vec::new(),
        }];
        let text = compared(&state, None, None).unwrap();
        assert!(text.contains("no revisions"), "{text}");
        state.store.set_idea_draft(project.id, id, &draft).unwrap();
        let text = compared(&state, None, None).unwrap();
        assert!(text.contains("only one revision"), "{text}");
        state.store.set_idea_draft(project.id, id, &[]).unwrap();

        let history = |state: &State, wanted| {
            let answer = state.idea_history(&project, id, wanted)?;
            answer.part(0)
        };
        let text = history(&state, None).unwrap();
        let (removed, first) = text.split_once("- Revision 1, made 2").unwrap();
        assert!(removed.contains("- Revision 2, made 2"), "{text}");
        assert!(removed.contains("It removed the draft."), "{text}");
        assert!(first.contains("It has 0 milestones and 1 task."), "{text}");
        let text = history(&state, Some(1)).unwrap();
        assert!(text.ends_with("## New task rails: Lay rails\n\nOf steel"));

        let text = compared(&state, None, None).unwrap();
        assert!(text.contains("## Removed task rails: Lay rails"), "{text}");
        let text = compared(&state, Some(2), Some(2)).unwrap();
        assert!(text.contains("are equal"), "{text}");
        for error in [history(&state, Some(3)), compared(&state, None, Some(3))] {
            assert!(error.unwrap_err().0.contains("no revision 3"));
        }

        let other = tempfile::tempdir().unwrap();
        let other = state.store.project_at(other.path()).unwrap();
        assert!(state.idea_history(&other, id, None).is_err());
        assert!(state.compared_revisions(&other, id, None, None).is_err());
    }
}
