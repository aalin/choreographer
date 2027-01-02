//! The plan of a project: milestones, tasks and what they depend on.
//!
//! A graph never changes in place. [`Graph::apply`] turns a list of edits into the next graph,
//! or explains why that is not possible.

use crate::approach::{ApproachMark, ApproachSetting};
use crate::assignment::AssignmentState;
use crate::cause::Cause;
use crate::idea::IdeaId;
use crate::image::{Image, ImageId};
use crate::model::{Choice, Named};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct TaskId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MilestoneId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    pub id: MilestoneId,
    pub title: String,
    pub goal: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub milestone: Option<MilestoneId>,
    pub title: String,
    /// What the task is about. This is what the user approves.
    pub description: String,
    /// What a worker needs to know. Written shortly before the task can start.
    pub specification: Option<String>,
    /// The files and directories that the work will probably change, relative to the project.
    /// They belong to the specification.
    #[serde(default)]
    pub paths: BTreeSet<String>,
    /// The planner thinks that an agent can review the work instead of the user.
    #[serde(default)]
    pub agent_review: bool,
    /// Which model works on it. Without a choice, it is the setting for workers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<Choice>,
    /// Whether the worker shows its approach first. Without a mark, the user's setting decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approach_first: Option<ApproachMark>,
    pub depends_on: BTreeSet<TaskId>,
    /// The task does not start until it is released. The text says why, and may be empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_hold: Option<String>,
    /// What the user attached, or the planner from the conversation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    /// The idea that it comes from, whose decisions it has to follow. No edit changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<IdeaId>,
}

impl Task {
    /// Also removes what belongs to the specification. Returns whether there was one.
    pub fn remove_specification(&mut self) -> bool {
        self.paths.clear();
        self.model.take_if(|choice| !choice.is_of_user());
        self.approach_first.take_if(|mark| !mark.is_of_user());
        self.specification.take().is_some()
    }

    fn has_choice_of_user(&self) -> bool {
        self.model.as_ref().is_some_and(Choice::is_of_user)
    }

    /// Whether both tasks will probably change the same code.
    pub fn overlaps(&self, other: &Task) -> bool {
        let mut paths = self.paths.iter();
        paths.any(|path| other.paths.iter().any(|other| paths_overlap(path, other)))
    }
}

/// Whether the paths are the same, or one lies inside the other.
fn paths_overlap(one: &str, other: &str) -> bool {
    path_parts(one)
        .zip(path_parts(other))
        .all(|(one, other)| one == other)
}

/// The components of a path. The project's own directory, `.`, has none.
fn path_parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
}

/// Open tasks that one worker gets together, with one review and one commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// At least two. No task is in several groups.
    pub tasks: BTreeSet<TaskId>,
    /// What they have in common. May be empty.
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    pub milestones: Vec<Milestone>,
    /// In the order in which they start, as far as their dependencies and paths allow it.
    /// Tasks of the same group are next to each other.
    pub tasks: Vec<Task>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
}

/// Points to something that exists, or to something that the same change adds.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reference {
    Id(i64),
    Key(String),
}

/// A part of a task that is split.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub key: String,
    pub title: String,
    pub description: String,
    /// Other parts that have to be done first.
    #[serde(default)]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    AddMilestone {
        key: String,
        title: String,
        #[serde(default)]
        goal: String,
    },
    UpdateMilestone {
        milestone: Reference,
        title: Option<String>,
        goal: Option<String>,
    },
    /// Only possible when the milestone has no tasks.
    RemoveMilestone { milestone: Reference },
    AddTask {
        key: String,
        milestone: Option<Reference>,
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        depends_on: Vec<Reference>,
    },
    UpdateTask {
        task: Reference,
        title: Option<String>,
        description: Option<String>,
        milestone: Option<Reference>,
    },
    /// Other tasks stop depending on it.
    RemoveTask { task: Reference },
    SetDependencies {
        task: Reference,
        depends_on: Vec<Reference>,
    },
    SetSpecification {
        task: Reference,
        specification: String,
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        agent_review: bool,
        /// Does not replace what the user chose.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<Named>,
        /// The worker shows its approach before it changes anything. Does not replace what the user
        /// chose.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        approach_first: Option<bool>,
    },
    /// Replaces a task by parts with the same scope. The parts inherit its place, its
    /// dependencies, its images, what the user chose for it and that it is on hold. What depended on
    /// the task depends on all parts.
    SplitTask { task: Reference, into: Vec<Part> },
    /// Changes when a task starts. It is placed in front of `before`, or at the end.
    MoveTask {
        task: Reference,
        before: Option<Reference>,
    },
    /// Keeps a task from starting. Only the reason changes if it is on hold already.
    HoldTask {
        task: Reference,
        #[serde(default)]
        reason: String,
    },
    /// Lets a task that is on hold start again.
    ReleaseTask { task: Reference },
    /// Replaces the images of a task. Also possible while a worker has it.
    SetImages {
        task: Reference,
        images: Vec<ImageId>,
    },
    /// Chooses the model for the user, or the setting for workers. Agents name one in
    /// `SetSpecification` instead.
    SetModel {
        task: Reference,
        model: Option<String>,
    },
    /// Decides for the user whether the worker shows its approach first. Agents use
    /// `SetSpecification` instead.
    SetApproachFirst { task: Reference, is_wanted: bool },
    /// Gives all these tasks to one worker. A group whose tasks are all among them is replaced.
    GroupTasks {
        tasks: Vec<Reference>,
        #[serde(default)]
        text: String,
    },
    /// Dissolves the group of this task. All its tasks stay as they are.
    UngroupTasks { task: Reference },
}

impl Edit {
    /// Whether the user has to agree. This is decided by the kind of the edit, because an
    /// agent's own judgement of its change would not protect anybody.
    pub fn needs_approval(&self) -> bool {
        !matches!(
            self,
            Self::SetDependencies { .. }
                | Self::SetSpecification { .. }
                | Self::SplitTask { .. }
                | Self::MoveTask { .. }
                | Self::HoldTask { .. }
                | Self::ReleaseTask { .. }
                | Self::SetImages { .. }
                | Self::GroupTasks { .. }
                | Self::UngroupTasks { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ProposalId(pub i64);

/// Who wanted a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    User,
    Planner,
    /// An agent that the user connected.
    Mcp,
}

impl Author {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Planner => "planner",
            Self::Mcp => "mcp",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::User, Self::Planner, Self::Mcp]
            .into_iter()
            .find(|author| author.as_str() == text)
    }

    /// The start of a sentence about a change that waits for the user.
    pub fn proposes(self) -> &'static str {
        match self {
            Self::User => "You propose",
            Self::Planner => "The planner proposes",
            Self::Mcp => "A connected agent proposes",
        }
    }
}

/// One step in the history of a graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub number: i64,
    pub author: Author,
    pub reason: String,
    /// The findings and decisions behind it, if its author named any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<Cause>,
    pub edits: Vec<Edit>,
    /// Why the architect accepted it, if the user left the decision to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_by_architect: Option<String>,
    /// Milliseconds since 1970.
    pub at: i64,
}

/// A change that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: ProposalId,
    pub author: Author,
    pub reason: String,
    /// As in [`Revision`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<Cause>,
    /// When it was made, in milliseconds since the Unix epoch. Nothing if the daemon is older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<i64>,
    pub edits: Vec<Edit>,
    /// The revision that `result` builds on.
    pub revision: i64,
    /// The graph after this change, or why it does not fit any more. New tasks get their final
    /// number when the change is accepted.
    pub result: Result<Graph, String>,
}

/// A proposal whose decision the user left to the architect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandedOver {
    pub proposal: ProposalId,
    pub state: HandedOverState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandedOverState {
    /// The architect has it, or it waits for its turn.
    Deciding {
        /// Milliseconds since the Unix epoch.
        since: i64,
    },
    /// The architect leaves it to the user, with this advice.
    LeftToUser { advice: String },
    /// There is no decision, so the user decides. This sentence says why.
    Failed { why: String },
}

impl HandedOverState {
    /// Since when the architect has it, if it still decides.
    pub fn deciding_since(&self) -> Option<i64> {
        match self {
            Self::Deciding { since } => Some(*since),
            Self::LeftToUser { .. } | Self::Failed { .. } => None,
        }
    }
}

/// What is known about the work on a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    /// Nobody works on it.
    Open,
    /// A worker has it, or had it and did not finish.
    Assigned,
    /// It is finished, but its changes are not in the integration branch yet.
    Finished,
    /// Other tasks can build on it.
    Satisfied,
}

impl Progress {
    /// What the state of a task's newest assignment means for the task.
    pub fn of(work: Option<AssignmentState>) -> Self {
        use AssignmentState::{
            Approved, Cancelled, Done, Failed, InReview, NeedsInput, Queued, Reviewing, Running,
        };
        match work {
            None | Some(Cancelled) => Self::Open,
            Some(Queued | Running | NeedsInput | Failed) => Self::Assigned,
            Some(Reviewing | InReview | Approved) => Self::Finished,
            Some(Done) => Self::Satisfied,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    /// Somebody put it on hold. It can wait for other tasks, too.
    OnHold,
    /// It waits for other tasks.
    Blocked,
    /// It could start if it had a specification.
    NeedsSpecification,
    Ready,
    /// It is assigned or finished.
    Taken,
}

pub type ProgressOf<'a> = dyn Fn(TaskId) -> Progress + 'a;

/// Hands out permanent numbers for new tasks and milestones, and knows those of images.
pub trait Numbers {
    fn task(&mut self) -> TaskId;
    fn milestone(&mut self) -> MilestoneId;
    /// An image of the project, if there is one with this number.
    fn image(&mut self, id: ImageId) -> Option<Image>;
}

impl Graph {
    pub fn task(&self, id: TaskId) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn group_of(&self, id: TaskId) -> Option<&Group> {
        self.groups.iter().find(|group| group.tasks.contains(&id))
    }

    /// The tasks that a worker gets together with this one, which is among them, in the order in
    /// which they have to be done: that of the graph, but each after those that it needs.
    pub fn together(&self, task: TaskId) -> Vec<&Task> {
        let Some(group) = self.group_of(task) else {
            return self.task(task).into_iter().collect();
        };
        let is_member = |task: &&Task| group.tasks.contains(&task.id);
        let mut rest: Vec<&Task> = self.tasks.iter().filter(is_member).collect();
        let mut order: Vec<&Task> = Vec::new();
        while !rest.is_empty() {
            let is_free = |task: &&Task| {
                let mut others = rest.iter().filter(|other| other.id != task.id);
                !others.any(|other| task.depends_on.contains(&other.id))
            };
            // There is always one, because dependencies have no circle.
            let next = rest.iter().position(is_free).unwrap_or(0);
            order.push(rest.remove(next));
        }
        order
    }

    /// Whether a task can start. Those of a group have the same answer, because they start together.
    pub fn readiness(&self, task: &Task, progress: &ProgressOf<'_>) -> Readiness {
        let tasks = self.together(task.id);
        let is_inside = |id: &TaskId| tasks.iter().any(|task| task.id == *id);
        let satisfied = |id: &TaskId| is_inside(id) || progress(*id) == Progress::Satisfied;
        if progress(task.id) != Progress::Open {
            Readiness::Taken
        } else if tasks.iter().any(|task| task.on_hold.is_some()) {
            Readiness::OnHold
        } else if !tasks
            .iter()
            .all(|task| task.depends_on.iter().all(satisfied))
        {
            Readiness::Blocked
        } else if tasks.iter().any(|task| task.specification.is_none()) {
            Readiness::NeedsSpecification
        } else {
            Readiness::Ready
        }
    }

    /// The different models that were chosen for these tasks. Nothing is the setting for workers.
    /// One worker can only use one, so a group with several gets the setting for workers.
    pub fn models_of<'a>(
        &self,
        tasks: impl IntoIterator<Item = &'a TaskId>,
    ) -> BTreeSet<Option<&str>> {
        let tasks = tasks.into_iter().filter_map(|id| self.task(*id));
        let choices = tasks.map(|task| task.model.as_ref());
        choices
            .map(|choice| choice.and_then(|choice| choice.name.as_deref()))
            .collect()
    }

    /// Whether the worker of these tasks has to show its approach first. It hands in one for all of
    /// them, so a single task that needs it is enough.
    pub fn needs_approach<'a>(
        &self,
        tasks: impl IntoIterator<Item = &'a TaskId>,
        setting: ApproachSetting,
    ) -> bool {
        let mut tasks = tasks.into_iter().filter_map(|id| self.task(*id));
        tasks.any(|task| setting.applies_to(task.approach_first.as_ref()))
    }

    /// Dissolves the group of a task, if it is in one.
    pub fn dissolve(&mut self, id: TaskId) {
        self.groups.retain(|group| !group.tasks.contains(&id));
    }

    /// Takes a task out of its group, if it is in one. A single task is no group.
    pub fn leave_group(&mut self, id: TaskId) {
        for group in &mut self.groups {
            group.tasks.remove(&id);
        }
        self.groups.retain(|group| group.tasks.len() > 1);
    }

    /// Places a task in front of another one, or at the end. A group moves as a whole and is never
    /// cut in two. Only within its group, a task moves alone.
    pub fn place(&mut self, id: TaskId, before: Option<TaskId>) {
        let group = self.group_of(id).map(|group| group.tasks.clone());
        let mut moved = group.unwrap_or_else(|| BTreeSet::from([id]));
        let mut before = before;
        if before.is_some_and(|before| moved.contains(&before)) {
            moved = BTreeSet::from([id]);
        } else if let Some(other) = before.and_then(|before| self.group_of(before)) {
            let first = self
                .tasks
                .iter()
                .find(|task| other.tasks.contains(&task.id));
            before = first.map(|task| task.id);
        }
        let (moved, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tasks)
            .into_iter()
            .partition(|task| moved.contains(&task.id));
        self.tasks = others;
        let place = self.tasks.iter().position(|task| Some(task.id) == before);
        let place = place.unwrap_or(self.tasks.len());
        self.tasks.splice(place..place, moved);
    }

    /// Makes all edits of `author`, or none. A task that is not open cannot be changed any more.
    pub fn apply(
        &self,
        edits: &[Edit],
        author: Author,
        progress: &ProgressOf<'_>,
        numbers: &mut dyn Numbers,
    ) -> Result<Graph, String> {
        if edits.is_empty() {
            return Err("the change is empty".into());
        }
        let mut change = Change {
            graph: self.clone(),
            tasks: BTreeMap::new(),
            milestones: BTreeMap::new(),
            author,
            progress,
        };
        // First give everything new a number, so that edits can refer to it in any order.
        for edit in edits {
            change.number(edit, numbers)?;
        }
        for (index, edit) in edits.iter().enumerate() {
            let problem = |problem| format!("edit {}: {problem}", index + 1);
            change.make(edit, numbers).map_err(problem)?;
        }
        change.graph.check()?;
        Ok(change.graph)
    }

    fn check(&self) -> Result<(), String> {
        for task in &self.tasks {
            for dependency in &task.depends_on {
                if self.task(*dependency).is_none() {
                    let (task, dependency) = (task.id.0, dependency.0);
                    return Err(format!(
                        "task {task} depends on task {dependency}, which does not exist"
                    ));
                }
            }
        }
        let names = |cycle: &[TaskId]| {
            let names: Vec<_> = cycle.iter().map(|id| id.0.to_string()).collect();
            names.join(" -> ")
        };
        if let Some(cycle) = cycle(self.tasks.iter().map(|t| (t.id, t.depends_on.clone()))) {
            return Err(format!(
                "these tasks depend on each other: {}",
                names(&cycle)
            ));
        }
        // A group starts and ends as a whole, so it counts as its first task here.
        let whole = |id: TaskId| {
            self.group_of(id)
                .map_or(id, |group| *group.tasks.first().expect("a group has tasks"))
        };
        let mut needs: BTreeMap<TaskId, BTreeSet<TaskId>> = BTreeMap::new();
        for task in &self.tasks {
            let own = whole(task.id);
            let others = task.depends_on.iter().map(|id| whole(*id));
            let others = others.filter(|other| *other != own);
            needs.entry(own).or_default().extend(others);
        }
        let Some(cycle) = cycle(needs.into_iter()) else {
            return Ok(());
        };
        let groups = cycle[1..].iter().filter_map(|id| self.group_of(*id));
        let groups: Vec<_> = groups
            .map(|group| format!("tasks {}", listed(&group.tasks)))
            .collect();
        Err(format!(
            "the group of {} would wait for itself: {}. A task outside of a group must not be \
             between two of its tasks",
            groups.join(" and that of "),
            names(&cycle)
        ))
    }
}

/// Tasks that depend on each other in a circle, starting and ending with the same one.
fn cycle(needs: impl Iterator<Item = (TaskId, BTreeSet<TaskId>)>) -> Option<Vec<TaskId>> {
    let mut open: BTreeMap<_, _> = needs.collect();
    loop {
        let before = open.len();
        let free = |needs: &BTreeSet<TaskId>| !needs.iter().any(|id| open.contains_key(id));
        let done: Vec<_> = open
            .iter()
            .filter(|(_, needs)| free(needs))
            .map(|(id, _)| *id)
            .collect();
        for id in done {
            open.remove(&id);
        }
        if open.len() == before {
            break;
        }
    }
    // Everything that is left has a dependency that is left too, so following them must
    // come back to a task that was seen before.
    let mut path = vec![*open.keys().next()?];
    loop {
        let last = path[path.len() - 1];
        let next = *open[&last].iter().find(|id| open.contains_key(id))?;
        let seen = path.iter().position(|id| *id == next);
        path.push(next);
        if let Some(start) = seen {
            return Some(path.split_off(start));
        }
    }
}

/// The numbers of tasks as a text, such as "4, 5 and 6".
pub fn listed<'a>(ids: impl IntoIterator<Item = &'a TaskId>) -> String {
    let mut names: Vec<_> = ids.into_iter().map(|id| id.0.to_string()).collect();
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}

impl Graph {
    /// The plan as a document with checkboxes.
    pub fn to_markdown(&self, progress: &ProgressOf<'_>) -> String {
        let mut text = String::from("# Plan\n");
        let headings = self
            .milestones
            .iter()
            .map(|m| (Some(m.id), &*m.title, &*m.goal));
        for (id, title, goal) in headings.chain([(None, "Without a milestone", "")]) {
            let tasks: Vec<_> = self
                .tasks
                .iter()
                .filter(|task| task.milestone == id)
                .collect();
            if id.is_none() && tasks.is_empty() {
                continue;
            }
            text += &format!("\n## {title}\n");
            if !goal.is_empty() {
                text += &format!("\n{goal}\n");
            }
            text += "\n";
            for task in tasks {
                let done = matches!(progress(task.id), Progress::Finished | Progress::Satisfied);
                let mark = if done { "x" } else { " " };
                text += &format!("- [{mark}] {}. {}", task.id.0, task.title);
                if !task.depends_on.is_empty() {
                    let needs = task.depends_on.iter().map(|id| id.0.to_string());
                    text += &format!(" (after {})", needs.collect::<Vec<_>>().join(", "));
                }
                if let Some(group) = self.group_of(task.id) {
                    let others = group.tasks.iter().filter(|id| **id != task.id);
                    text += &format!(" (together with {})", listed(others));
                }
                if let Some(reason) = &task.on_hold {
                    text += &format!(" ({})", on_hold(reason));
                }
                text += "\n";
                for line in task.description.lines() {
                    text += format!("  {line}").trim_end();
                    text += "\n";
                }
            }
        }
        text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Changed,
    Removed,
}

impl Kind {
    pub fn sign(self) -> &'static str {
        match self {
            Self::Added => "+",
            Self::Changed => "~",
            Self::Removed => "-",
        }
    }
}

/// How a milestone or task differs between two graphs, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub kind: Kind,
    /// Nothing for a milestone.
    pub task: Option<TaskId>,
    /// Without the number of the task.
    pub title: String,
    pub details: Vec<Detail>,
}

impl Difference {
    /// The title with the number of the task.
    pub fn name(&self) -> String {
        match self.task {
            Some(task) => format!("{} {}", task.0, self.title),
            None => self.title.clone(),
        }
    }

    /// The details to show below the title. It already says how something new is called.
    pub fn below_title(&self) -> impl Iterator<Item = &Detail> {
        self.details.iter().filter(|detail| {
            let is_title = matches!(detail, Detail::Line(line) if line.starts_with("Title: "));
            self.kind != Kind::Added || !is_title
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// Something in one line.
    Line(String),
    /// Markdown that somebody wrote.
    Text {
        /// Nothing if it is the description.
        name: Option<&'static str>,
        text: String,
        /// The text that it replaces. Empty if there was none.
        old: String,
    },
}

impl Detail {
    fn text(name: Option<&'static str>, text: &str) -> Option<Self> {
        let (text, old) = (text.to_owned(), String::new());
        (!text.is_empty()).then_some(Self::Text { name, text, old })
    }

    /// Returns nothing if `all` has the same. Otherwise a text gets the one that it replaces.
    fn changed_since(mut self, all: &[Self]) -> Option<Self> {
        if all.contains(&self) {
            return None;
        }
        if let Self::Text { name, old, .. } = &mut self {
            let before = all.iter().find_map(|detail| match detail {
                Self::Text {
                    name: other, text, ..
                } if other == name => Some(text),
                _ => None,
            });
            *old = before.cloned().unwrap_or_default();
        }
        Some(self)
    }
}

impl Graph {
    /// What changes when `next` replaces this graph.
    pub fn differences(&self, next: &Graph) -> Vec<Difference> {
        let mut found = Vec::new();
        let mut note = |old: Option<Vec<Detail>>,
                        new: Option<Vec<Detail>>,
                        task: Option<TaskId>,
                        title: String,
                        more: Vec<String>| {
            let (kind, mut details) = match (old, new) {
                (None, Some(new)) => (Kind::Added, new),
                (Some(_), None) => (Kind::Removed, Vec::new()),
                (Some(old), Some(new)) if old != new || !more.is_empty() => {
                    let changed = new.into_iter().filter_map(|new| new.changed_since(&old));
                    (Kind::Changed, changed.collect())
                }
                _ => return,
            };
            details.extend(more.into_iter().map(Detail::Line));
            found.push(Difference {
                kind,
                task,
                title,
                details,
            });
        };
        let describe = |milestone: &Milestone| {
            let goal = Detail::text(None, &milestone.goal);
            let title = Detail::Line(format!("Title: {}", milestone.title));
            goal.into_iter().chain([title]).collect::<Vec<_>>()
        };
        for new in &next.milestones {
            let old = self.milestones.iter().find(|old| old.id == new.id);
            let title = format!("Milestone: {}", new.title);
            let goal_gone = old.is_some_and(|old| !old.goal.is_empty() && new.goal.is_empty());
            let more = goal_gone.then(|| "No goal any more".to_owned());
            note(
                old.map(describe),
                Some(describe(new)),
                None,
                title,
                more.into_iter().collect(),
            );
        }
        for old in &self.milestones {
            if !next.milestones.iter().any(|new| new.id == old.id) {
                let title = format!("Milestone: {}", old.title);
                note(Some(Vec::new()), None, None, title, Vec::new());
            }
        }
        let moved = self.moved(next);
        for (index, new) in next.tasks.iter().enumerate() {
            let before = self.task(new.id);
            let lost = before
                .map(|old| self.lost(old, next, new))
                .unwrap_or_default();
            let old = before.map(|old| self.describe(old));
            let place = moved.contains(&new.id).then(|| {
                let verb = if old.is_some() { "Moved" } else { "Placed" };
                match next.tasks.get(index + 1) {
                    Some(after) => format!("{verb} before {} {}", after.id.0, after.title),
                    None if old.is_some() => "Moved to the end".into(),
                    None => "Placed at the end".into(),
                }
            });
            note(
                old,
                Some(next.describe(new)),
                Some(new.id),
                new.title.clone(),
                lost.into_iter().map(String::from).chain(place).collect(),
            );
        }
        for old in &self.tasks {
            if next.task(old.id).is_none() {
                note(
                    Some(Vec::new()),
                    None,
                    Some(old.id),
                    old.title.clone(),
                    Vec::new(),
                );
            }
        }
        found
    }

    /// The tasks of `next` that are not where they would be if nobody had moved a task: first
    /// those of this graph, then the new ones by their numbers. As few as possible, so a task
    /// whose position only shifted is not among them. If two neighbours changed places, it is the
    /// one that is now first.
    fn moved(&self, next: &Graph) -> BTreeSet<TaskId> {
        let rank = |task: &Task| {
            let old = self.tasks.iter().position(|old| old.id == task.id);
            (old.unwrap_or(self.tasks.len()), task.id)
        };
        let ranks: Vec<_> = next.tasks.iter().map(rank).collect();
        // Find the longest list of tasks that kept their order. For each task: how many old and
        // new tasks the longest list that ends with it has, and the task before it in that list.
        // Old tasks count more, because the parts of a split task are new but were not moved.
        let mut lists: Vec<((usize, usize), Option<usize>)> = Vec::new();
        for (index, rank) in ranks.iter().enumerate() {
            let earlier = (0..index).filter(|earlier| ranks[*earlier] < *rank);
            let before = earlier.max_by_key(|earlier| (lists[*earlier].0, *earlier));
            let (old, new) = before.map_or((0, 0), |before| lists[before].0);
            let length = match rank.0 < self.tasks.len() {
                true => (old + 1, new),
                false => (old, new + 1),
            };
            lists.push((length, before));
        }
        let mut moved: BTreeSet<_> = next.tasks.iter().map(|task| task.id).collect();
        let mut kept = (0..lists.len()).max_by_key(|index| (lists[*index].0, *index));
        while let Some(index) = kept {
            moved.remove(&next.tasks[index].id);
            kept = lists[index].1;
        }
        moved
    }

    /// Names what `new` no longer has, compared with `old`, which is a task of this graph.
    /// `next` is the graph that `new` belongs to.
    fn lost(&self, old: &Task, next: &Graph, new: &Task) -> Vec<&'static str> {
        // Every field is named, so a field that is added later has to be considered here.
        let Task {
            id: _,
            milestone,
            title: _,
            description,
            specification,
            paths,
            agent_review,
            model,
            approach_first,
            depends_on,
            on_hold,
            images,
            idea: _,
        } = old;
        let spec_gone = specification
            .as_deref()
            .is_some_and(|text| !text.is_empty())
            && new.specification.as_deref().is_none_or(str::is_empty);
        let group_text_gone = self
            .group_of(new.id)
            .is_some_and(|group| !group.text.is_empty())
            && next
                .group_of(new.id)
                .is_some_and(|group| group.text.is_empty());
        let lines = [
            (
                on_hold.is_some() && new.on_hold.is_none(),
                "Not on hold any more",
            ),
            (
                !images.is_empty() && new.images.is_empty(),
                "No images any more",
            ),
            (
                self.group_of(new.id).is_some() && next.group_of(new.id).is_none(),
                "Not in a group any more",
            ),
            (
                !depends_on.is_empty() && new.depends_on.is_empty(),
                "Needs no other task any more",
            ),
            (
                milestone.is_some() && new.milestone.is_none(),
                "Not in a milestone any more",
            ),
            (
                !description.is_empty() && new.description.is_empty(),
                "No description any more",
            ),
            (spec_gone, "No specification any more"),
            (
                !paths.is_empty() && new.paths.is_empty(),
                "No likely changes any more",
            ),
            (
                model.is_some() && new.model.is_none(),
                "No model of its own any more",
            ),
            (
                approach_first.is_some() && new.approach_first.is_none(),
                "No choice about the approach any more",
            ),
            (group_text_gone, "Nothing about the group any more"),
            (
                *agent_review && !new.agent_review,
                "An agent does not review the work any more",
            ),
        ];
        lines
            .into_iter()
            .filter(|(gone, _)| *gone)
            .map(|(_, line)| line)
            .collect()
    }

    fn describe(&self, task: &Task) -> Vec<Detail> {
        let mut lines = Vec::new();
        let milestone = self
            .milestones
            .iter()
            .find(|m| Some(m.id) == task.milestone);
        if let Some(milestone) = milestone {
            lines.push(Detail::Line(format!("In {}", milestone.title)));
        }
        if !task.depends_on.is_empty() {
            let needs = task.depends_on.iter().map(|id| {
                let title = self.task(*id).map_or("", |task| &task.title);
                format!("{} {title}", id.0)
            });
            let needs = needs.collect::<Vec<_>>().join(", ");
            lines.push(Detail::Line(format!("Needs: {needs}")));
        }
        if let Some(reason) = &task.on_hold {
            let mut text = on_hold(reason);
            text.replace_range(..1, "O");
            lines.push(Detail::Line(text));
        }
        if let Some(group) = self.group_of(task.id) {
            let others = self.together(task.id).into_iter();
            let others = others.filter(|other| other.id != task.id);
            let others: Vec<_> = others.map(|t| format!("{} {}", t.id.0, t.title)).collect();
            let text = format!("Done together with: {}", others.join(", "));
            lines.push(Detail::Line(text));
            lines.extend(Detail::text(Some("About the group"), &group.text));
        }
        lines.extend(Detail::text(None, &task.description));
        let specification = task.specification.as_deref().unwrap_or_default();
        lines.extend(Detail::text(Some("Specification"), specification));
        if !task.paths.is_empty() {
            let paths: Vec<_> = task.paths.iter().map(String::as_str).collect();
            lines.push(Detail::Line(format!(
                "Files likely to change: {}",
                paths.join(", ")
            )));
        }
        if let Some(choice) = &task.model {
            lines.push(Detail::Line(format!("Model: {choice}")));
        }
        if let Some(mark) = &task.approach_first {
            lines.push(Detail::Line(format!("Approach first: {mark}")));
        }
        if task.agent_review {
            lines.push(Detail::Line("An agent reviews the work".into()));
        }
        if !task.images.is_empty() {
            let images = task.images.iter();
            let images: Vec<_> = images
                .map(|image| format!("{} {}", image.id.0, image.name))
                .collect();
            lines.push(Detail::Line(format!("Images: {}", images.join(", "))));
        }
        // A title that changed has to show up, although the heading has it too.
        lines.push(Detail::Line(format!("Title: {}", task.title)));
        lines
    }
}

/// Says that a task is on hold, and why if there is a reason.
pub fn on_hold(reason: &str) -> String {
    match reason {
        "" => "on hold".into(),
        reason => format!("on hold: {reason}"),
    }
}

struct Change<'a> {
    graph: Graph,
    /// The numbers of what this change adds, by the key that the author chose.
    tasks: BTreeMap<String, TaskId>,
    milestones: BTreeMap<String, MilestoneId>,
    author: Author,
    progress: &'a ProgressOf<'a>,
}

impl Change<'_> {
    fn number(&mut self, edit: &Edit, numbers: &mut dyn Numbers) -> Result<(), String> {
        let taken = |key: &str| format!("the key {key:?} is used twice");
        let keys: Vec<&String> = match edit {
            Edit::AddMilestone { key, .. } => {
                let id = numbers.milestone();
                let old = self.milestones.insert(key.clone(), id);
                return old.map_or(Ok(()), |_| Err(taken(key)));
            }
            Edit::AddTask { key, .. } => vec![key],
            Edit::SplitTask { into, .. } => into.iter().map(|part| &part.key).collect(),
            _ => Vec::new(),
        };
        for key in keys {
            if self.tasks.insert(key.clone(), numbers.task()).is_some() {
                return Err(taken(key));
            }
        }
        Ok(())
    }

    fn make(&mut self, edit: &Edit, numbers: &mut dyn Numbers) -> Result<(), String> {
        match edit {
            Edit::AddMilestone { key, title, goal } => {
                let milestone = Milestone {
                    id: self.milestones[key],
                    title: filled(title)?,
                    goal: goal.trim().into(),
                };
                self.graph.milestones.push(milestone);
            }
            Edit::UpdateMilestone {
                milestone,
                title,
                goal,
            } => {
                let index = self.milestone(milestone)?;
                let milestone = &mut self.graph.milestones[index];
                if let Some(title) = title {
                    milestone.title = filled(title)?;
                }
                if let Some(goal) = goal {
                    milestone.goal = goal.trim().into();
                }
            }
            Edit::RemoveMilestone { milestone } => {
                let index = self.milestone(milestone)?;
                let id = self.graph.milestones[index].id;
                if self
                    .graph
                    .tasks
                    .iter()
                    .any(|task| task.milestone == Some(id))
                {
                    return Err(format!("milestone {} still has tasks", id.0));
                }
                self.graph.milestones.remove(index);
            }
            Edit::AddTask {
                key,
                milestone,
                title,
                description,
                depends_on,
            } => {
                let task = Task {
                    id: self.tasks[key],
                    milestone: self.milestone_id(milestone.as_ref())?,
                    title: filled(title)?,
                    description: description.trim().into(),
                    specification: None,
                    paths: BTreeSet::new(),
                    agent_review: false,
                    model: None,
                    approach_first: None,
                    depends_on: self.ids(depends_on)?,
                    on_hold: None,
                    images: Vec::new(),
                    idea: None,
                };
                self.graph.tasks.push(task);
            }
            Edit::UpdateTask {
                task,
                title,
                description,
                milestone,
            } => {
                let index = self.open_task(task)?;
                let milestone = self.milestone_id(milestone.as_ref())?;
                let task = &mut self.graph.tasks[index];
                if let Some(title) = title {
                    task.title = filled(title)?;
                }
                if let Some(description) = description {
                    task.description = description.trim().into();
                }
                if title.is_some() || description.is_some() {
                    // It was written for something else.
                    task.remove_specification();
                }
                task.milestone = milestone.or(task.milestone);
            }
            Edit::RemoveTask { task } => {
                let index = self.open_task(task)?;
                let id = self.graph.tasks.remove(index).id;
                for task in &mut self.graph.tasks {
                    task.depends_on.remove(&id);
                }
                self.graph.leave_group(id);
            }
            Edit::SetDependencies { task, depends_on } => {
                let index = self.open_task(task)?;
                self.graph.tasks[index].depends_on = self.ids(depends_on)?;
            }
            Edit::SetSpecification {
                task,
                specification,
                paths,
                agent_review,
                model,
                approach_first,
            } => {
                let index = self.open_task(task)?;
                let task = &mut self.graph.tasks[index];
                task.specification = Some(filled(specification)?);
                task.paths = paths
                    .iter()
                    .map(|path| clean_path(path))
                    .collect::<Result<_, _>>()?;
                task.agent_review = *agent_review;
                if model.is_some() && self.author == Author::User || !task.has_choice_of_user() {
                    let choice = model.as_ref().map(|named| {
                        Ok::<_, String>(Choice {
                            name: Some(filled(&named.name)?),
                            by: self.author,
                            reason: one_line(&filled(&named.reason)?),
                        })
                    });
                    task.model = choice.transpose()?;
                }
                let is_of_user = |mark: &ApproachMark| mark.is_of_user();
                if approach_first.is_some() && self.author == Author::User
                    || !task.approach_first.as_ref().is_some_and(is_of_user)
                {
                    task.approach_first = approach_first.map(|is_wanted| ApproachMark {
                        is_wanted,
                        by: self.author,
                    });
                }
            }
            Edit::SplitTask { task, into } => self.split(task, into)?,
            Edit::MoveTask { task, before } => {
                let index = self.open_task(task)?;
                let id = self.graph.tasks[index].id;
                let before = before.as_ref().map(|before| self.position(before));
                let before = before.transpose()?.map(|index| self.graph.tasks[index].id);
                if before == Some(id) {
                    return Err(format!("task {} cannot be placed before itself", id.0));
                }
                self.graph.place(id, before);
            }
            Edit::HoldTask { task, reason } => {
                let index = self.open_task(task)?;
                self.graph.tasks[index].on_hold = Some(one_line(reason));
            }
            Edit::ReleaseTask { task } => {
                // Only an open task can be on hold, and a task that is not can stay as it is.
                let index = self.position(task)?;
                self.graph.tasks[index].on_hold = None;
            }
            Edit::SetImages { task, images } => {
                let index = self.position(task)?;
                let task = &mut self.graph.tasks[index];
                if (self.progress)(task.id) == Progress::Satisfied {
                    return Err(format!("task {} is already done", task.id.0));
                }
                let mut found: Vec<Image> = Vec::new();
                for id in images {
                    let image = numbers.image(*id);
                    let image =
                        image.ok_or_else(|| format!("this project has no image {}", id.0))?;
                    if !found.contains(&image) {
                        found.push(image);
                    }
                }
                task.images = found;
            }
            Edit::SetModel { task, model } => {
                if self.author != Author::User {
                    return Err("only the user can use set_model. Name the model in \
                                set_specification instead"
                        .into());
                }
                let index = self.open_task(task)?;
                self.graph.tasks[index].model = Some(Choice {
                    name: model.clone(),
                    by: Author::User,
                    reason: String::new(),
                });
            }
            Edit::SetApproachFirst { task, is_wanted } => {
                if self.author != Author::User {
                    return Err(
                        "only the user can use set_approach_first. Use approach_first in \
                                set_specification instead"
                            .into(),
                    );
                }
                let index = self.open_task(task)?;
                self.graph.tasks[index].approach_first = Some(ApproachMark {
                    is_wanted: *is_wanted,
                    by: Author::User,
                });
            }
            Edit::GroupTasks { tasks, text } => self.group(tasks, text)?,
            Edit::UngroupTasks { task } => {
                let index = self.open_task(task)?;
                let id = self.graph.tasks[index].id;
                if self.graph.group_of(id).is_none() {
                    return Err(format!("task {} is in no group", id.0));
                }
                self.graph.dissolve(id);
            }
        }
        Ok(())
    }

    fn group(&mut self, tasks: &[Reference], text: &str) -> Result<(), String> {
        let mut group = Group {
            tasks: BTreeSet::new(),
            text: text.trim().into(),
        };
        for task in tasks {
            let index = self.open_task(task)?;
            group.tasks.insert(self.graph.tasks[index].id);
        }
        if group.tasks.len() < 2 {
            return Err("a group needs at least two tasks".into());
        }
        for id in &group.tasks {
            if let Some(old) = self.graph.group_of(*id)
                && !old.tasks.is_subset(&group.tasks)
            {
                return Err(format!(
                    "task {} is already in the group of tasks {}. Dissolve that group first, or \
                     name all of its tasks",
                    id.0,
                    listed(&old.tasks)
                ));
            }
        }
        let graph = &mut self.graph;
        graph
            .groups
            .retain(|old| old.tasks.is_disjoint(&group.tasks));
        // The others follow the first one, whose place they get.
        let is_member = |task: &Task| group.tasks.contains(&task.id);
        let place = graph.tasks.iter().position(is_member).unwrap_or(0);
        let (members, others): (Vec<_>, Vec<_>) = std::mem::take(&mut graph.tasks)
            .into_iter()
            .partition(is_member);
        graph.tasks = others;
        graph.tasks.splice(place..place, members);
        graph.groups.push(group);
        Ok(())
    }

    fn split(&mut self, task: &Reference, into: &[Part]) -> Result<(), String> {
        if into.len() < 2 {
            return Err("a task has to be split into at least two parts".into());
        }
        let index = self.open_task(task)?;
        let whole = self.graph.tasks.remove(index);
        let ids: BTreeSet<_> = into.iter().map(|part| self.tasks[&part.key]).collect();
        for task in &mut self.graph.tasks {
            if task.depends_on.remove(&whole.id) {
                task.depends_on.extend(&ids);
            }
        }
        let mut parts = Vec::new();
        for part in into {
            let mut depends_on = whole.depends_on.clone();
            for key in &part.depends_on {
                let id = self.tasks.get(key).filter(|id| ids.contains(id));
                depends_on.insert(*id.ok_or_else(|| format!("there is no part {key:?}"))?);
            }
            parts.push(Task {
                id: self.tasks[&part.key],
                milestone: whole.milestone,
                title: filled(&part.title)?,
                description: part.description.trim().into(),
                specification: None,
                paths: BTreeSet::new(),
                agent_review: false,
                model: whole.model.clone().filter(Choice::is_of_user),
                approach_first: whole.approach_first.filter(ApproachMark::is_of_user),
                depends_on,
                on_hold: whole.on_hold.clone(),
                images: whole.images.clone(),
                idea: whole.idea,
            });
        }
        self.graph.tasks.splice(index..index, parts);
        for group in &mut self.graph.groups {
            if group.tasks.remove(&whole.id) {
                group.tasks.extend(&ids);
            }
        }
        Ok(())
    }

    fn task_id(&self, reference: &Reference) -> Result<TaskId, String> {
        match reference {
            Reference::Id(id) => Ok(TaskId(*id)),
            Reference::Key(key) => {
                let id = self.tasks.get(key).copied();
                id.ok_or_else(|| format!("this change adds no task {key:?}"))
            }
        }
    }

    fn ids(&self, references: &[Reference]) -> Result<BTreeSet<TaskId>, String> {
        references
            .iter()
            .map(|reference| self.task_id(reference))
            .collect()
    }

    fn position(&self, reference: &Reference) -> Result<usize, String> {
        let id = self.task_id(reference)?;
        let index = self.graph.tasks.iter().position(|task| task.id == id);
        index.ok_or_else(|| match reference {
            Reference::Id(id) => format!("there is no task {id}"),
            Reference::Key(key) => format!(
                "there is no task {key:?} at this point. Put the edit that adds it before this one"
            ),
        })
    }

    /// The position of a task that may still be changed.
    fn open_task(&self, reference: &Reference) -> Result<usize, String> {
        let index = self.position(reference)?;
        let id = self.graph.tasks[index].id;
        if (self.progress)(id) != Progress::Open {
            return Err(format!(
                "task {} was already given to a worker. Add a follow-up task instead",
                id.0
            ));
        }
        Ok(index)
    }

    fn milestone(&self, reference: &Reference) -> Result<usize, String> {
        let id = match reference {
            Reference::Id(id) => MilestoneId(*id),
            Reference::Key(key) => *self
                .milestones
                .get(key)
                .ok_or_else(|| format!("this change adds no milestone {key:?}"))?,
        };
        let index = self
            .graph
            .milestones
            .iter()
            .position(|milestone| milestone.id == id);
        index.ok_or_else(|| format!("there is no milestone {}", id.0))
    }

    fn milestone_id(&self, reference: Option<&Reference>) -> Result<Option<MilestoneId>, String> {
        let index = reference
            .map(|reference| self.milestone(reference))
            .transpose()?;
        Ok(index.map(|index| self.graph.milestones[index].id))
    }
}

/// For a text that is shown in one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn filled(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("a title or text is empty".into());
    }
    Ok(text.into())
}

/// Checks a path that a task will probably change, and removes what has no meaning in it.
fn clean_path(path: &str) -> Result<String, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("a path is empty".into());
    }
    if path.starts_with('/') {
        return Err(format!(
            "the path {path:?} is absolute. Write it relative to the project"
        ));
    }
    let parts: Vec<_> = path_parts(path).collect();
    if parts.contains(&"..") {
        return Err(format!("the path {path:?} must not contain \"..\""));
    }
    // It would match nothing, so the overlap would go unnoticed.
    if path.contains('*') {
        return Err(format!(
            "the path {path:?} is a pattern. Name a file or a directory"
        ));
    }
    Ok(match parts.is_empty() {
        true => ".".into(),
        false => parts.join("/"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Counter(i64);

    impl Numbers for Counter {
        fn task(&mut self) -> TaskId {
            self.0 += 1;
            TaskId(self.0)
        }
        fn milestone(&mut self) -> MilestoneId {
            self.0 += 1;
            MilestoneId(self.0)
        }
        fn image(&mut self, id: ImageId) -> Option<Image> {
            (id.0 < 10).then(|| image(id.0))
        }
    }

    fn image(id: i64) -> Image {
        Image {
            id: ImageId(id),
            name: format!("{id}.png"),
            file: format!("{id}{id}.png"),
        }
    }

    fn key(key: &str) -> Reference {
        Reference::Key(key.into())
    }

    fn add(name: &str, depends_on: &[&str]) -> Edit {
        Edit::AddTask {
            key: name.into(),
            milestone: None,
            title: name.into(),
            description: String::new(),
            depends_on: depends_on.iter().map(|name| key(name)).collect(),
        }
    }

    fn needs(task: i64, depends_on: &[i64]) -> Edit {
        Edit::SetDependencies {
            task: Reference::Id(task),
            depends_on: depends_on.iter().copied().map(Reference::Id).collect(),
        }
    }

    fn apply(graph: &Graph, edits: &[Edit]) -> Result<Graph, String> {
        apply_with(graph, edits, &|_| Progress::Open)
    }

    fn apply_with(
        graph: &Graph,
        edits: &[Edit],
        progress: &ProgressOf<'_>,
    ) -> Result<Graph, String> {
        let highest = graph.tasks.iter().map(|task| task.id.0).max();
        graph.apply(
            edits,
            Author::Planner,
            progress,
            &mut Counter(highest.unwrap_or(0)),
        )
    }

    /// Tasks 1 <- 2 <- 3.
    fn chain() -> Graph {
        let edits = [add("a", &[]), add("b", &["a"]), add("c", &["b"])];
        apply(&Graph::default(), &edits).unwrap()
    }

    fn dependencies(graph: &Graph, id: i64) -> Vec<i64> {
        graph
            .task(TaskId(id))
            .unwrap()
            .depends_on
            .iter()
            .map(|id| id.0)
            .collect()
    }

    #[test]
    fn edits_can_refer_to_something_that_is_added_later() {
        let graph = apply(&Graph::default(), &[add("a", &["b"]), add("b", &[])]).unwrap();
        assert_eq!(dependencies(&graph, 1), [2]);
    }

    #[test]
    fn cycles_are_rejected_and_named() {
        let error = apply(&chain(), &[needs(1, &[3])]).unwrap_err();
        assert_eq!(error, "these tasks depend on each other: 1 -> 3 -> 2 -> 1");
        assert!(apply(&chain(), &[needs(1, &[1])]).is_err());
    }

    #[test]
    fn unknown_and_empty_things_are_rejected() {
        let mut empty = add("x", &[]);
        if let Edit::AddTask { title, .. } = &mut empty {
            *title = "  ".into();
        }
        let unknown = Edit::RemoveTask {
            task: Reference::Id(9),
        };
        for edits in [
            vec![],
            vec![empty],
            vec![unknown],
            vec![needs(1, &[9])],
            vec![add("x", &["y"])],
            vec![add("x", &[]), add("x", &[])],
        ] {
            assert!(apply(&chain(), &edits).is_err(), "{edits:?}");
        }
    }

    #[test]
    fn a_task_waits_for_its_dependencies_and_a_specification() {
        let specification = "Do it".into();
        let edit = Edit::SetSpecification {
            task: Reference::Id(2),
            specification,
            paths: Vec::new(),
            agent_review: false,
            model: None,
            approach_first: None,
        };
        let graph = apply(&chain(), &[edit]).unwrap();
        let readiness = |first| {
            let progress = move |id| {
                if id == TaskId(1) {
                    first
                } else {
                    Progress::Open
                }
            };
            [1, 2, 3].map(|id| graph.readiness(graph.task(TaskId(id)).unwrap(), &progress))
        };
        use Readiness::{Blocked, NeedsSpecification, Ready, Taken};
        assert_eq!(
            readiness(Progress::Open),
            [NeedsSpecification, Blocked, Blocked]
        );
        // Finished is not enough: the changes are not where the next worker starts.
        assert_eq!(readiness(Progress::Finished), [Taken, Blocked, Blocked]);
        assert_eq!(readiness(Progress::Satisfied), [Taken, Ready, Blocked]);
    }

    #[test]
    fn assigned_tasks_are_locked_but_can_get_followers() {
        let assigned = |id| {
            if id == TaskId(1) {
                Progress::Assigned
            } else {
                Progress::Open
            }
        };
        let task = Reference::Id(1);
        for edit in [
            Edit::RemoveTask { task: task.clone() },
            Edit::SetSpecification {
                task,
                specification: "New".into(),
                paths: Vec::new(),
                agent_review: false,
                model: None,
                approach_first: None,
            },
            needs(1, &[]),
        ] {
            let error = apply_with(&chain(), &[edit], &assigned).unwrap_err();
            assert!(error.contains("already given"), "{error}");
        }
        let follower = [
            add("d", &[]),
            Edit::SetDependencies {
                task: key("d"),
                depends_on: vec![Reference::Id(1)],
            },
        ];
        assert!(apply_with(&chain(), &follower, &assigned).is_ok());
    }

    #[test]
    fn images_are_set_by_their_numbers_also_for_a_new_task() {
        let set = |task, images: &[i64]| Edit::SetImages {
            task,
            images: images.iter().copied().map(ImageId).collect(),
        };
        let edits = [add("d", &[]), set(key("d"), &[2, 1, 2])];
        assert!(!edits[1].needs_approval());
        let graph = apply(&chain(), &edits).unwrap();
        assert_eq!(graph.task(TaskId(4)).unwrap().images, [image(2), image(1)]);
        let shown = chain().differences(&graph);
        let images = Detail::Line("Images: 2 2.png, 1 1.png".into());
        assert!(shown[0].details.contains(&images), "{shown:?}");

        let error = apply(&graph, &[set(Reference::Id(4), &[11])]).unwrap_err();
        assert_eq!(error, "edit 1: this project has no image 11");
        let none = apply(&graph, &[set(Reference::Id(4), &[])]).unwrap();
        let shown = graph.differences(&none);
        assert_eq!(
            shown[0].details,
            [Detail::Line("No images any more".into())]
        );

        let work = |progress| apply_with(&graph, &[set(Reference::Id(4), &[1])], &|_| progress);
        assert!(work(Progress::Assigned).is_ok());
        assert!(work(Progress::Satisfied).is_err());
    }

    #[test]
    fn a_split_keeps_the_place_in_the_graph() {
        let part = |name: &str, depends_on: &[&str]| Part {
            key: name.into(),
            title: name.into(),
            description: String::new(),
            depends_on: depends_on.iter().map(|&name| name.into()).collect(),
        };
        let into = vec![part("x", &[]), part("y", &["x"])];
        let split = Edit::SplitTask {
            task: Reference::Id(2),
            into,
        };
        assert!(!split.needs_approval());
        let graph = apply(&chain(), &[split]).unwrap();
        assert!(graph.task(TaskId(2)).is_none());
        assert_eq!(dependencies(&graph, 3), [4, 5]);
        assert_eq!(dependencies(&graph, 4), [1]);
        assert_eq!(dependencies(&graph, 5), [1, 4]);
        assert_eq!(order(&graph), [1, 4, 5, 3]);
        let graph = apply(&graph, &[add("new", &[])]).unwrap();
        assert_eq!(order(&graph), [1, 4, 5, 3, 6]);
        assert!(graph.tasks.iter().all(|task| task.on_hold.is_none()));

        let into = vec![part("x", &[]), part("y", &["x"])];
        let task = Reference::Id(2);
        let edits = [hold(2, "later"), Edit::SplitTask { task, into }];
        let graph = apply(&chain(), &edits).unwrap();
        let reasons = graph.tasks.iter().map(|task| task.on_hold.as_deref());
        let expected = [None, Some("later"), Some("later"), None];
        assert_eq!(reasons.collect::<Vec<_>>(), expected);
    }

    fn order(graph: &Graph) -> Vec<i64> {
        graph.tasks.iter().map(|task| task.id.0).collect()
    }

    fn place(task: i64, before: Option<i64>) -> Edit {
        Edit::MoveTask {
            task: Reference::Id(task),
            before: before.map(Reference::Id),
        }
    }

    #[test]
    fn a_task_can_be_moved_up_down_and_to_the_end() {
        for (task, before, expected) in [
            (3, Some(1), [3, 1, 2]),
            (3, Some(2), [1, 3, 2]),
            (1, Some(3), [2, 1, 3]),
            (1, None, [2, 3, 1]),
            // It is there already.
            (1, Some(2), [1, 2, 3]),
            (3, None, [1, 2, 3]),
        ] {
            let edit = place(task, before);
            assert!(!edit.needs_approval());
            let graph = apply(&chain(), &[edit]).unwrap();
            assert_eq!(order(&graph), expected, "{task} before {before:?}");
        }
    }

    #[test]
    fn an_approach_is_needed_by_the_users_choice_then_the_setting_then_the_mark() {
        use ApproachSetting::{Always, Marked, Never};
        let specify = |task, approach_first| Edit::SetSpecification {
            task: Reference::Id(task),
            specification: "Do it".into(),
            paths: Vec::new(),
            agent_review: false,
            model: None,
            approach_first,
        };
        let choose = |task, is_wanted| Edit::SetApproachFirst {
            task: Reference::Id(task),
            is_wanted,
        };
        let by = |graph: &Graph, author, edits: &[Edit]| {
            let progress = |_| Progress::Open;
            graph.apply(edits, author, &progress, &mut Counter(3))
        };
        let needs = |graph: &Graph, tasks: &[i64]| {
            let tasks: Vec<_> = tasks.iter().copied().map(TaskId).collect();
            [Marked, Always, Never].map(|setting| graph.needs_approach(&tasks, setting))
        };
        assert!(by(&chain(), Author::Planner, &[choose(1, true)]).is_err());

        let marked = by(&chain(), Author::Planner, &[specify(1, Some(true))]).unwrap();
        assert_eq!(needs(&marked, &[1]), [true, true, false]);
        assert_eq!(needs(&marked, &[2]), [false, true, false]);
        // One worker shows a single approach for all of its tasks.
        assert_eq!(needs(&marked, &[2, 1]), [true, true, false]);
        // The mark of the planner belongs to the specification.
        let again = by(&marked, Author::Planner, &[specify(1, None)]).unwrap();
        assert_eq!(again.tasks[0].approach_first, None);

        for is_wanted in [true, false] {
            let chosen = by(&marked, Author::User, &[choose(1, is_wanted)]).unwrap();
            assert_eq!(needs(&chosen, &[1]), [is_wanted; 3]);
            let mut later = by(&chosen, Author::Planner, &[specify(1, Some(!is_wanted))]).unwrap();
            assert_eq!(needs(&later, &[1]), [is_wanted; 3]);
            later.tasks[0].remove_specification();
            assert_eq!(needs(&later, &[1]), [is_wanted; 3]);
            let part = |key: &str| Part {
                key: key.into(),
                title: key.into(),
                description: String::new(),
                depends_on: Vec::new(),
            };
            let split = Edit::SplitTask {
                task: Reference::Id(1),
                into: vec![part("a"), part("b")],
            };
            let parts = by(&chosen, Author::Planner, &[split]).unwrap();
            let marks = parts.tasks[..2].iter().map(|task| task.approach_first);
            assert!(
                marks
                    .into_iter()
                    .all(|mark| mark == chosen.tasks[0].approach_first)
            );
        }
    }

    #[test]
    fn a_moved_task_stays_the_same() {
        let specified = Edit::SetSpecification {
            task: Reference::Id(3),
            specification: "Do it".into(),
            paths: vec!["src".into()],
            agent_review: true,
            model: None,
            approach_first: None,
        };
        let old = apply(&chain(), &[specified]).unwrap();
        let next = apply(&old, &[place(3, Some(1))]).unwrap();
        assert_eq!(next.tasks[0], old.tasks[2]);
    }

    #[test]
    fn a_move_can_use_keys_of_the_same_change() {
        let keys = |task: &str, before: &str| Edit::MoveTask {
            task: key(task),
            before: Some(key(before)),
        };
        let edits = [add("d", &[]), add("e", &[]), keys("e", "d")];
        assert_eq!(order(&apply(&chain(), &edits).unwrap()), [1, 2, 3, 5, 4]);
        let error = apply(&chain(), &[keys("d", "d"), add("d", &[])]).unwrap_err();
        assert!(error.contains("\"d\" at this point"), "{error}");
    }

    #[test]
    fn a_move_that_makes_no_sense_is_refused() {
        let assigned = |id| match id {
            TaskId(1) => Progress::Assigned,
            _ => Progress::Open,
        };
        for (task, before, problem) in [
            (2, Some(2), "task 2 cannot be placed before itself"),
            (2, Some(9), "there is no task 9"),
            (9, None, "there is no task 9"),
            (1, None, "task 1 was already given to a worker"),
        ] {
            let error = apply_with(&chain(), &[place(task, before)], &assigned).unwrap_err();
            assert!(error.contains(problem), "{error}");
        }
        // Another task may still be placed before the one that a worker has.
        let graph = apply_with(&chain(), &[place(3, Some(1))], &assigned).unwrap();
        assert_eq!(order(&graph), [3, 1, 2]);
    }

    fn hold(task: i64, reason: &str) -> Edit {
        Edit::HoldTask {
            task: Reference::Id(task),
            reason: reason.into(),
        }
    }

    fn release(task: i64) -> Edit {
        Edit::ReleaseTask {
            task: Reference::Id(task),
        }
    }

    #[test]
    fn a_task_on_hold_keeps_everything_else() {
        let specified = Edit::SetSpecification {
            task: Reference::Id(2),
            specification: "Do it".into(),
            paths: vec!["src".into()],
            agent_review: true,
            model: None,
            approach_first: None,
        };
        let old = apply(&chain(), &[specified]).unwrap();
        for edit in [hold(2, ""), release(2)] {
            assert!(!edit.needs_approval());
        }
        let held = apply(&old, &[hold(2, " until\nMonday ")]).unwrap();
        assert_eq!(held.tasks[1].on_hold.as_deref(), Some("until Monday"));
        assert_eq!(apply(&held, &[release(2)]).unwrap(), old);
        let no_reason = apply(&held, &[hold(2, " ")]).unwrap();
        assert_eq!(no_reason.tasks[1].on_hold.as_deref(), Some(""));

        let readiness = |first| {
            let progress = move |id| match id {
                TaskId(1) => first,
                _ => Progress::Open,
            };
            [&held, &old].map(|graph| graph.readiness(&graph.tasks[1], &progress))
        };
        use Readiness::{Blocked, OnHold, Ready};
        assert_eq!(readiness(Progress::Open), [OnHold, Blocked]);
        assert_eq!(readiness(Progress::Satisfied), [OnHold, Ready]);
    }

    #[test]
    fn only_an_open_task_can_be_put_on_hold() {
        for progress in [Progress::Assigned, Progress::Finished, Progress::Satisfied] {
            let error = apply_with(&chain(), &[hold(1, "")], &|_| progress).unwrap_err();
            assert!(error.contains("already given to a worker"), "{error}");
        }
        assert!(apply(&chain(), &[hold(9, "")]).is_err());
        // Releasing it twice does no harm, although it can have started after the first time.
        let again = apply_with(&chain(), &[release(1)], &|_| Progress::Assigned);
        assert_eq!(again.unwrap(), chain());
        assert!(apply(&chain(), &[release(9)]).is_err());
    }

    #[test]
    fn differences_and_the_document_say_what_is_on_hold() {
        let details = |old: &Graph, next: &Graph| -> Vec<_> {
            let found = old.differences(next).into_iter();
            found
                .map(|d| (d.kind, d.name(), shown(&d.details)))
                .collect()
        };
        let changed =
            |title: &str, detail: &str| vec![(Kind::Changed, title.to_owned(), detail.to_owned())];
        let old = chain();
        let held = apply(&old, &[hold(2, "until Monday")]).unwrap();
        let expected = changed("2 b", "On hold: until Monday");
        assert_eq!(details(&old, &held), expected);
        assert_eq!(details(&held, &old), changed("2 b", "Not on hold any more"));
        let no_reason = apply(&held, &[hold(2, "")]).unwrap();
        assert_eq!(details(&held, &no_reason), changed("2 b", "On hold"));

        let text = held.to_markdown(&|_| Progress::Open);
        assert!(text.contains("2. b (after 1) (on hold: until Monday)\n"));
        let text = no_reason.to_markdown(&|_| Progress::Open);
        assert!(text.contains("2. b (after 1) (on hold)\n"));
    }

    #[test]
    fn differences_name_everything_a_task_loses() {
        let details = |old: &Graph, next: &Graph| -> Vec<_> {
            let found = old.differences(next).into_iter();
            found
                .map(|d| (d.kind, d.name(), shown(&d.details)))
                .collect()
        };
        let mut old = chain();
        old.milestones.push(Milestone {
            id: MilestoneId(1),
            title: "First".into(),
            goal: "Goal".into(),
        });
        old.groups = vec![Group {
            tasks: BTreeSet::from([TaskId(2), TaskId(3)]),
            text: "Shared".into(),
        }];
        let task = &mut old.tasks[1];
        task.milestone = Some(MilestoneId(1));
        task.description = "What b is".into();
        task.specification = Some("Do it".into());
        task.paths = BTreeSet::from(["src".to_owned()]);
        task.model = Some(Choice {
            name: Some("fast".into()),
            by: Author::Planner,
            reason: "Simple".into(),
        });
        task.approach_first = Some(ApproachMark {
            is_wanted: true,
            by: Author::Planner,
        });
        task.on_hold = Some("later".into());
        task.images = vec![Image {
            id: ImageId(1),
            name: "a.png".into(),
            file: "1.png".into(),
        }];
        task.agent_review = true;

        let mut next = old.clone();
        next.milestones[0].goal.clear();
        next.groups[0].text.clear();
        let task = &mut next.tasks[1];
        task.milestone = None;
        task.depends_on.clear();
        task.description.clear();
        task.specification = None;
        task.paths.clear();
        task.model = None;
        task.approach_first = None;
        task.on_hold = None;
        task.images.clear();
        task.agent_review = false;

        let lines = [
            "Not on hold any more",
            "No images any more",
            "Needs no other task any more",
            "Not in a milestone any more",
            "No description any more",
            "No specification any more",
            "No likely changes any more",
            "No model of its own any more",
            "No choice about the approach any more",
            "Nothing about the group any more",
            "An agent does not review the work any more",
        ];
        let expected = vec![
            (
                Kind::Changed,
                "Milestone: First".to_owned(),
                "No goal any more".to_owned(),
            ),
            (Kind::Changed, "2 b".to_owned(), lines.join("; ")),
            // The group of task 3 lost its text as well.
            (
                Kind::Changed,
                "3 c".to_owned(),
                "Nothing about the group any more".to_owned(),
            ),
        ];
        assert_eq!(details(&old, &next), expected);
    }

    #[test]
    fn differences_announce_an_agent_review_when_it_is_set_or_taken_away() {
        let details = |old: &Graph, next: &Graph| -> Vec<_> {
            let found = old.differences(next).into_iter();
            found
                .map(|d| (d.kind, d.name(), shown(&d.details)))
                .collect()
        };
        let old = chain();
        let mut set = old.clone();
        set.tasks[2].agent_review = true;
        let changed = |detail: &str| vec![(Kind::Changed, "3 c".to_owned(), detail.to_owned())];
        assert_eq!(details(&old, &set), changed("An agent reviews the work"));
        let taken = "An agent does not review the work any more";
        assert_eq!(details(&set, &old), changed(taken));
        let mut added = apply(&old, &[add("d", &[])]).unwrap();
        added.tasks[3].agent_review = true;
        let found = details(&old, &added);
        assert_eq!(found[0].2, "An agent reviews the work; Title: d");
    }

    #[test]
    fn a_new_description_makes_the_specification_outdated() {
        let task = || Reference::Id(1);
        let specified = Edit::SetSpecification {
            task: task(),
            specification: "Old".into(),
            paths: vec!["src".into()],
            agent_review: false,
            model: None,
            approach_first: None,
        };
        let update = Edit::UpdateTask {
            task: task(),
            title: None,
            description: Some("Something else".into()),
            milestone: None,
        };
        let graph = apply(&chain(), &[specified, update]).unwrap();
        let task = graph.task(TaskId(1)).unwrap();
        assert_eq!(task.specification, None);
        assert!(task.paths.is_empty());
    }

    #[test]
    fn a_milestone_with_tasks_stays() {
        let milestone = Edit::AddMilestone {
            key: "m".into(),
            title: "First".into(),
            goal: String::new(),
        };
        let mut task = add("a", &[]);
        if let Edit::AddTask { milestone, .. } = &mut task {
            *milestone = Some(key("m"));
        }
        let graph = apply(&Graph::default(), &[milestone, task]).unwrap();
        let remove = Edit::RemoveMilestone {
            milestone: Reference::Id(graph.milestones[0].id.0),
        };
        assert!(apply(&graph, std::slice::from_ref(&remove)).is_err());
        let first = Edit::RemoveTask {
            task: Reference::Id(graph.tasks[0].id.0),
        };
        assert!(
            apply(&graph, &[first, remove])
                .unwrap()
                .milestones
                .is_empty()
        );
    }

    #[test]
    fn differences_show_what_was_added_changed_and_removed() {
        let old = chain();
        let edits = [
            Edit::RemoveTask {
                task: Reference::Id(1),
            },
            needs(3, &[]),
            add("d", &["e"]),
            add("e", &[]),
        ];
        let next = apply(&old, &edits).unwrap();
        let found: Vec<_> = old
            .differences(&next)
            .into_iter()
            .map(|d| (d.kind, d.name()))
            .collect();
        let expected = [
            // It no longer needs the task that was removed.
            (Kind::Changed, "2 b"),
            (Kind::Changed, "3 c"),
            (Kind::Added, "4 d"),
            (Kind::Added, "5 e"),
            (Kind::Removed, "1 a"),
        ];
        assert_eq!(
            found,
            expected.map(|(kind, title)| (kind, title.to_owned()))
        );
        let added = &old.differences(&next)[2];
        assert_eq!(shown(&added.details), "Needs: 5 e; Title: d");
        assert!(old.differences(&old).is_empty());
    }

    fn shown(details: &[Detail]) -> String {
        let details = details.iter().map(|detail| match detail {
            Detail::Line(line) => line.as_str(),
            Detail::Text { text, .. } => text,
        });
        details.collect::<Vec<_>>().join("; ")
    }

    #[test]
    fn a_text_that_changed_comes_with_the_one_that_it_replaces() {
        let text = |name, text: &str, old: &str| Detail::Text {
            name,
            text: text.into(),
            old: old.into(),
        };
        let mut old = chain();
        old.tasks[0].description = "One\n\n- a".into();
        let mut next = old.clone();
        next.tasks[0].description = "One\n\n- a\n- b".into();
        next.tasks[0].specification = Some("Do it".into());
        let found = old.differences(&next);
        let expected = [
            text(None, "One\n\n- a\n- b", "One\n\n- a"),
            text(Some("Specification"), "Do it", ""),
        ];
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].details, expected);
    }

    #[test]
    fn differences_name_only_the_task_that_was_moved() {
        let edits = ["a", "b", "c", "d"].map(|name| add(name, &[]));
        let old = apply(&Graph::default(), &edits).unwrap();
        let split = Edit::SplitTask {
            task: Reference::Id(2),
            into: ["x", "y"]
                .map(|name| Part {
                    key: name.into(),
                    title: name.into(),
                    description: String::new(),
                    depends_on: Vec::new(),
                })
                .into(),
        };
        let new_first = Edit::MoveTask {
            task: key("e"),
            before: Some(Reference::Id(1)),
        };
        use Kind::{Added, Changed, Removed};
        for (edits, expected) in [
            (
                vec![place(4, Some(1))],
                vec![(Changed, "4 d", "Moved before 1 a")],
            ),
            (
                vec![place(1, Some(4))],
                vec![(Changed, "1 a", "Moved before 4 d")],
            ),
            (
                vec![place(1, None)],
                vec![(Changed, "1 a", "Moved to the end")],
            ),
            // Both could have been moved.
            (
                vec![place(2, Some(1))],
                vec![(Changed, "2 b", "Moved before 1 a")],
            ),
            (vec![place(4, Some(1)), place(4, None)], vec![]),
            (
                vec![add("e", &[]), new_first],
                vec![(Added, "5 e", "Title: e; Placed before 1 a")],
            ),
            // The new task was not moved, although an old one is behind it now.
            (
                vec![add("e", &[]), place(1, None)],
                vec![
                    (Added, "5 e", "Title: e"),
                    (Changed, "1 a", "Moved to the end"),
                ],
            ),
            (
                vec![split],
                vec![
                    (Added, "5 x", "Title: x; Placed before 6 y"),
                    (Added, "6 y", "Title: y; Placed before 3 c"),
                    (Removed, "2 b", ""),
                ],
            ),
        ] {
            let next = apply(&old, &edits).unwrap();
            let found = old.differences(&next).into_iter();
            let found: Vec<_> = found
                .map(|d| (d.kind, d.name(), shown(&d.details)))
                .collect();
            let expected: Vec<_> = expected
                .into_iter()
                .map(|(kind, title, details)| (kind, title.to_owned(), details.to_owned()))
                .collect();
            assert_eq!(found, expected, "{edits:?}");
        }
    }

    #[test]
    fn a_graph_can_be_read_as_markdown() {
        let milestone = Edit::AddMilestone {
            key: "m".into(),
            title: "First".into(),
            goal: "It works.".into(),
        };
        let task = Edit::AddTask {
            key: "a".into(),
            milestone: Some(key("m")),
            title: "Base".into(),
            description: "Line 1\n\nLine 2".into(),
            depends_on: Vec::new(),
        };
        let graph = apply(&Graph::default(), &[milestone, task, add("top", &["a"])]).unwrap();
        let progress = |id| {
            if id == TaskId(2) {
                Progress::Finished
            } else {
                Progress::Open
            }
        };
        let expected = "# Plan\n\n## First\n\nIt works.\n\n- [x] 2. Base\n  Line 1\n\n  Line 2\n\
            \n## Without a milestone\n\n- [ ] 3. top (after 2)\n";
        assert_eq!(graph.to_markdown(&progress), expected);
    }

    fn with_paths(paths: &[&str]) -> Result<Task, String> {
        let edit = Edit::SetSpecification {
            task: Reference::Id(1),
            specification: "Do it".into(),
            paths: paths.iter().map(|&path| path.into()).collect(),
            agent_review: false,
            model: None,
            approach_first: None,
        };
        assert!(!edit.needs_approval());
        Ok(apply(&chain(), &[edit])?.tasks.remove(0))
    }

    #[test]
    fn paths_are_cleaned_and_checked() {
        let task = with_paths(&["./src//app/", "docs/mcp.md", "src/app", "./"]).unwrap();
        let paths: Vec<_> = task.paths.iter().map(String::as_str).collect();
        assert_eq!(paths, [".", "docs/mcp.md", "src/app"]);
        for (path, problem) in [
            ("/src", "absolute"),
            ("src/../docs", "\"..\""),
            ("..", "\"..\""),
            (" ", "empty"),
            ("src/*.rs", "pattern"),
        ] {
            let error = with_paths(&["docs", path]).unwrap_err();
            assert!(error.contains(problem), "{path}: {error}");
        }
    }

    #[test]
    fn tasks_overlap_if_a_path_is_the_same_or_inside_another() {
        for (one, other, expected) in [
            (&["src/app"][..], &["src/app"][..], true),
            (&["src"], &["src/app/main.rs"], true),
            (&["docs", "src/app/main.rs"], &["tests", "src/app"], true),
            (&["."], &["src"], true),
            // Whole names are compared.
            (&["src/app"], &["src/app.rs"], false),
            (&["src/app"], &["src/view", "app"], false),
            (&[], &["src"], false),
            (&[], &[], false),
        ] {
            let (one, other) = (with_paths(one).unwrap(), with_paths(other).unwrap());
            assert_eq!(one.overlaps(&other), expected, "{one:?} {other:?}");
            assert_eq!(other.overlaps(&one), expected, "{other:?} {one:?}");
        }
    }

    #[test]
    fn a_graph_from_before_there_were_paths_and_holds_can_be_read() {
        let json = r#"{"milestones":[],"tasks":[{"id":1,"milestone":null,"title":"Old",
            "description":"","specification":"Do it","agent_review":true,"depends_on":[]}]}"#;
        let graph: Graph = serde_json::from_str(json).unwrap();
        assert!(graph.tasks[0].paths.is_empty());
        assert_eq!(graph.tasks[0].on_hold, None);
        assert_eq!(graph.tasks[0].idea, None);
        let json = r#"{"edit":"set_specification","task":1,"specification":"Do it"}"#;
        let edit: Edit = serde_json::from_str(json).unwrap();
        assert!(matches!(edit, Edit::SetSpecification { paths, .. } if paths.is_empty()));
    }

    #[test]
    fn edits_can_be_written_as_json() {
        let json = r#"[{"edit":"add_task","key":"a","title":"A","depends_on":[1,"b"]}]"#;
        let edits: Vec<Edit> = serde_json::from_str(json).unwrap();
        let expected = vec![Reference::Id(1), key("b")];
        assert!(matches!(&edits[0], Edit::AddTask { depends_on, .. } if *depends_on == expected));
        assert!(serde_json::from_str::<Vec<Edit>>(r#"[{"edit":"remove_task","id":1}]"#).is_err());
        let json = r#"[{"edit":"move_task","task":3,"before":1},{"edit":"move_task","task":3}]"#;
        let edits: Vec<Edit> = serde_json::from_str(json).unwrap();
        assert_eq!(edits, [place(3, Some(1)), place(3, None)]);
        let json = r#"[{"edit":"hold_task","task":3,"reason":"later"},
            {"edit":"hold_task","task":3},{"edit":"release_task","task":3}]"#;
        let edits: Vec<Edit> = serde_json::from_str(json).unwrap();
        assert_eq!(edits, [hold(3, "later"), hold(3, ""), release(3)]);
    }

    fn group(tasks: &[i64]) -> Edit {
        Edit::GroupTasks {
            tasks: tasks.iter().copied().map(Reference::Id).collect(),
            text: " The same view ".into(),
        }
    }

    fn ungroup(task: i64) -> Edit {
        Edit::UngroupTasks {
            task: Reference::Id(task),
        }
    }

    fn grouped(graph: &Graph) -> Vec<Vec<i64>> {
        let ids = |group: &Group| group.tasks.iter().map(|id| id.0).collect();
        graph.groups.iter().map(ids).collect()
    }

    #[test]
    fn groups_that_make_no_sense_are_refused() {
        // 1 <- 2 <- 3, and 4 and 5 are free.
        let graph = apply(&chain(), &[add("d", &[]), add("e", &[])]).unwrap();
        let taken = |id: TaskId| match id.0 {
            5 => Progress::Assigned,
            _ => Progress::Open,
        };
        for (edits, reason) in [
            (
                vec![group(&[1])],
                "edit 1: a group needs at least two tasks",
            ),
            (
                vec![group(&[1, 1])],
                "edit 1: a group needs at least two tasks",
            ),
            (vec![group(&[1, 9])], "edit 1: there is no task 9"),
            (
                vec![group(&[4, 5])],
                "edit 1: task 5 was already given to a worker",
            ),
            (
                vec![group(&[1, 2]), group(&[2, 4])],
                "edit 2: task 2 is already in the group of tasks 1 and 2.",
            ),
            (vec![ungroup(1)], "edit 1: task 1 is in no group"),
            (
                vec![group(&[1, 3])],
                "the group of tasks 1 and 3 would wait for itself: 1 -> 2 -> 1.",
            ),
            // Also if the dependency comes later.
            (
                vec![group(&[1, 4]), group(&[2, 3]), needs(4, &[3])],
                "the group of tasks 2 and 3 and that of tasks 1 and 4 would wait for itself",
            ),
        ] {
            let error = apply_with(&graph, &edits, &taken).unwrap_err();
            assert!(error.starts_with(reason), "{error}");
        }
    }

    #[test]
    fn a_group_follows_the_changes_of_its_tasks() {
        let edits = [add("a", &[]), add("b", &[]), add("c", &[]), add("d", &[])];
        let graph = apply(&Graph::default(), &edits).unwrap();
        assert!(!group(&[1, 2]).needs_approval() && !ungroup(1).needs_approval());
        let graph = apply(&graph, &[group(&[2, 4])]).unwrap();
        assert_eq!(graph.groups[0].text, "The same view");
        // The others follow the first one, and all of them move together.
        assert_eq!(order(&graph), [1, 2, 4, 3]);
        let changed = |edits: &[Edit]| {
            let next = apply(&graph, edits).unwrap();
            (order(&next), grouped(&next))
        };
        let both = vec![vec![2, 4]];
        assert_eq!(
            changed(&[place(4, Some(1))]),
            (vec![2, 4, 1, 3], both.clone())
        );
        assert_eq!(
            changed(&[place(3, Some(4))]),
            (vec![1, 3, 2, 4], both.clone())
        );
        assert_eq!(changed(&[place(4, Some(2))]), (vec![1, 4, 2, 3], both));
        assert_eq!(changed(&[group(&[2, 3, 4])]).1, [[2, 3, 4]]);
        assert!(changed(&[ungroup(4)]).1.is_empty());
        let remove = Edit::RemoveTask {
            task: Reference::Id(4),
        };
        assert!(changed(&[remove]).1.is_empty());
        let part = |key: &str| Part {
            key: key.into(),
            title: key.into(),
            description: String::new(),
            depends_on: Vec::new(),
        };
        let split = Edit::SplitTask {
            task: Reference::Id(4),
            into: vec![part("x"), part("y")],
        };
        assert_eq!(changed(&[split]).1, [[2, 5, 6]]);
    }
}
