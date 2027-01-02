//! Ideas that the user discusses with an agent before any task exists. Each has a conversation of
//! its own, with questions, decisions and a draft of what will be planned.

use crate::assignment::Question;
use crate::graph::{Author, Edit, Graph, Reference};
use crate::protocol::{ChatMessage, PlannerNow};
use crate::question::QuestionId;
use serde::{Deserialize, Serialize};

/// Characters of a title that is made from the first message.
const MAX_TITLE: usize = 80;
/// What the user says to the agent to end the discussion. Its instructions explain what follows.
pub const DECIDE_REST: &str = "Decide the rest.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct IdeaId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DecisionId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdeaState {
    Open,
    /// Its draft became tasks.
    Planned,
    /// The user closed it without tasks.
    Closed,
}

/// An idea without its conversation, as lists show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaSummary {
    pub id: IdeaId,
    pub title: String,
    pub state: IdeaState,
    /// A draft of it became tasks, also if the idea was opened again since.
    pub was_planned: bool,
    /// Milliseconds since the Unix epoch, like `changed_at`.
    pub created_at: i64,
    pub changed_at: i64,
    /// How many groups of questions wait for the user.
    pub open_questions: usize,
    /// How many of them the user left to the architect, which still decides.
    #[serde(default)]
    pub questions_with_architect: usize,
    /// Its draft is not in the plan yet.
    #[serde(default)]
    pub has_draft: bool,
    /// The agent of this idea is in a turn.
    #[serde(default)]
    pub is_working: bool,
    /// Why the agent failed. It then waits until the user writes again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// When the question was asked that the architect has not answered yet, in milliseconds since
    /// the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architect_since: Option<i64>,
    /// When the oldest question that waits for the user was asked, like `architect_since`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_since: Option<i64>,
    /// When its draft changed last, if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drafted_at: Option<i64>,
    /// How many decisions were recorded.
    #[serde(default)]
    pub decisions: usize,
}

impl IdeaSummary {
    /// The title, or the number as long as there is none.
    pub fn name(&self) -> String {
        match self.title.as_str() {
            "" => format!("Idea {}", self.id.0),
            title => title.into(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.state == IdeaState::Open
    }

    /// Whether a question needs the user now. The architect does not have to have all of them.
    pub fn needs_answer(&self) -> bool {
        self.open_questions > self.questions_with_architect
    }

    /// Whether the agent has finished a draft, and the user has to decide about it. The draft
    /// itself may not have been read. Advice of the architect can still change it.
    pub fn draft_waits(&self) -> bool {
        let is_busy = self.is_working || self.architect_since.is_some();
        self.is_open() && self.has_draft && self.open_questions == 0 && !is_busy
    }
}

/// Those that can go on, and then the others. The newest is first in both, so that nothing
/// moves below the mouse when an agent writes.
pub fn ordered<T>(
    ideas: impl IntoIterator<Item = T>,
    summary: impl Fn(&T) -> &IdeaSummary,
) -> [Vec<T>; 2] {
    let (mut open, mut others): (Vec<_>, Vec<_>) =
        ideas.into_iter().partition(|idea| summary(idea).is_open());
    for ideas in [&mut open, &mut others] {
        ideas.sort_by_key(|idea| std::cmp::Reverse(summary(idea).id));
    }
    [open, others]
}

/// Something that was settled in the discussion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub id: DecisionId,
    pub text: String,
    /// The user, or the planner if the user left it to the agent.
    pub by: Author,
    /// The question that it follows from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<QuestionId>,
}

/// Who made a decision, as the agent of an idea says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decider {
    User,
    /// The user left it to the agent.
    Agent,
}

impl From<Decider> for Author {
    fn from(decider: Decider) -> Self {
        match decider {
            Decider::User => Self::User,
            Decider::Agent => Self::Planner,
        }
    }
}

/// The milestones and tasks that an idea would add to the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// Only [`Edit::AddMilestone`] and [`Edit::AddTask`]. Empty if there is no draft yet.
    pub edits: Vec<Edit>,
    /// Why the draft did not fit the newest graph when it was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misfit: Option<String>,
}

/// Everything about an idea.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    pub summary: IdeaSummary,
    /// The numbers of messages, and so those of questions, are not those of the normal chat.
    pub messages: Vec<ChatMessage>,
    /// Those that wait for the user, oldest first.
    pub questions: Vec<Question>,
    pub decisions: Vec<Decision>,
    pub draft: Draft,
    /// What the agent does while it writes nothing. Missing if that is not known, or if it is not
    /// working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_now: Option<PlannerNow>,
    /// What the agent has written of a message that is not complete.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent_text: String,
}

/// The first line of what the user wrote, shortened. Empty if there is no text.
pub fn title(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().trim();
    match line.char_indices().nth(MAX_TITLE) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.into(),
    }
}

/// Refuses decisions without a text, and those of others than the user and the planner.
pub fn check_decision(text: &str, by: Author) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("the text of the decision is empty".into());
    }
    if by == Author::Mcp {
        return Err("only the user and the planner can decide about an idea".into());
    }
    Ok(())
}

/// Refuses what no draft can have. [`Graph::apply`] checks the rest, but there an unknown task can
/// have the number that a new one gets, and errors name new tasks by numbers that nobody knows.
pub fn check_draft(edits: &[Edit], graph: &Graph) -> Result<(), String> {
    for (index, edit) in edits.iter().enumerate() {
        let depends_on = match edit {
            Edit::AddMilestone { .. } => continue,
            Edit::AddTask {
                key,
                depends_on,
                milestone,
                ..
            } => {
                if let Some(Reference::Id(id)) = milestone
                    && !graph.milestones.iter().any(|one| one.id.0 == *id)
                {
                    return Err(format!(
                        "task {key:?} belongs to milestone {id}, which does not exist"
                    ));
                }
                depends_on.iter().map(move |on| (key, on))
            }
            _ => {
                return Err(format!(
                    "edit {}: a draft can only add milestones and tasks",
                    index + 1
                ));
            }
        };
        for (key, on) in depends_on {
            if let Reference::Id(id) = on
                && !graph.tasks.iter().any(|task| task.id.0 == *id)
            {
                return Err(format!(
                    "task {key:?} depends on task {id}, which does not exist"
                ));
            }
        }
    }
    Ok(())
}
