//! What the page of a project shows: what needs the user, who works, and the tasks. The rules and
//! the words are those of the core, so that every client says the same.

use crate::messages::{About, Agent, Item, Need, Overview, Section, ToPage};
use choreographer_core::assignment::{
    Assignment, AssignmentState, Question, is_running, numbers_of, role_of, short_step_of,
};
use choreographer_core::graph::{Milestone, Progress, Task};
use choreographer_core::idea::IdeaSummary;
use choreographer_core::known::{Known, forget_replaced};
use choreographer_core::needs::{self, Note};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Event, Opened, Plan, TaskState};
use choreographer_core::queue::Queue;
use choreographer_core::state::{State, of_task, of_work};

/// What this keeps of an open project: first from [`Opened`], and then from the events.
pub struct Kept {
    project: Project,
    plan: Plan,
    assignments: Vec<Assignment>,
    /// Those of the planner.
    questions: Vec<Question>,
    ideas: Vec<IdeaSummary>,
}

/// What a page shows now. The parts are sent on their own, because the tasks are many and rarely
/// change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The project, the list of all projects, or what is wrong.
    first: ToPage,
    /// Nothing if the project is not open.
    tasks: Option<ToPage>,
}

impl From<ToPage> for Shown {
    fn from(first: ToPage) -> Self {
        Self { first, tasks: None }
    }
}

impl Shown {
    /// The parts that a page does not have yet, if this is the last that it got.
    pub fn new_since(&self, last: Option<&Self>) -> impl Iterator<Item = &ToPage> {
        let first = Some(&self.first).filter(|first| last.is_none_or(|last| last.first != **first));
        let had = last.and_then(|last| last.tasks.as_ref());
        let tasks = self.tasks.as_ref().filter(|tasks| had != Some(*tasks));
        first.into_iter().chain(tasks)
    }
}

impl Kept {
    pub fn new(opened: Opened) -> Self {
        Self {
            project: opened.project,
            plan: opened.plan,
            assignments: opened.assignments,
            questions: opened.questions,
            ideas: opened.ideas,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Returns whether the page may have to hear of it.
    pub fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::ProjectChanged { project } => self.project = project,
            Event::PlanChanged { plan } => {
                forget_replaced(&mut self.assignments, &self.plan, &plan);
                self.plan = plan;
            }
            Event::AssignmentChanged { assignment } => {
                replace(&mut self.assignments, assignment, |work| work.id);
            }
            Event::QuestionsChanged { questions } => self.questions = questions,
            Event::IdeaChanged { idea } => replace(&mut self.ideas, idea, |idea| idea.id),
            _ => return false,
        }
        true
    }

    pub fn shown(&self) -> Shown {
        let project = Box::new(self.project.clone());
        if self.project.state == ProjectState::Stopped {
            let overview = None;
            return ToPage::Project { project, overview }.into();
        }
        let overview = Some(Overview {
            needs: self.needs(),
            agents: self.agents(),
        });
        let sections = self.sections();
        Shown {
            first: ToPage::Project { project, overview },
            tasks: Some(ToPage::Tasks { sections }),
        }
    }

    fn known(&self) -> Known<'_> {
        Known {
            project: Some(&self.project),
            plan: &self.plan,
            assignments: &self.assignments,
        }
    }

    fn needs(&self) -> Vec<Need> {
        let notes = needs::notes(Some(&self.project)).into_iter().map(note);
        let decisions = needs::decisions(self.known(), &self.questions, &self.ideas);
        let decisions = decisions.into_iter().map(|need| Need {
            symbol: need.kind.symbol().into(),
            words: need.kind.words().into(),
            title: need.title,
            about: Some(need.about.into()),
        });
        notes.chain(decisions).collect()
    }

    fn agents(&self) -> Vec<Agent> {
        let running = self.assignments.iter().filter(|work| is_running(work));
        let mut agents: Vec<_> = running.map(|work| self.agent(work)).collect();
        if self.project.planning {
            agents.push(Agent {
                symbol: State::Working.symbol().into(),
                name: "Planner".into(),
                does: State::Working.words(),
                work: None,
            });
        }
        agents
    }

    fn agent(&self, work: &Assignment) -> Agent {
        let state = of_work(self.known(), work);
        let name = match self.known().task_of(work.id) {
            _ if !work.group.is_empty() => format!("Tasks {}", numbers_of(work)),
            Some(task) => format!("Task {}", task.0),
            None => work.title.clone(),
        };
        let does = match short_step_of(work) {
            Some(_) if state == State::WorkPausing => state.words(),
            Some(step) if state.is_adapting() => format!("{}: {step}", state.words()),
            Some(step) => step,
            None => state.words(),
        };
        Agent {
            symbol: state.symbol().into(),
            name: format!("{name} {}", role_of(work)),
            does,
            work: Some(work.id),
        }
    }

    /// The tasks in the order of the TUI: by milestone, those without one, and other work.
    fn sections(&self) -> Vec<Section> {
        let known = self.known();
        let queue = Queue::new(known);
        let tasks_of = |milestone: Option<&Milestone>| {
            let id = milestone.map(|milestone| milestone.id);
            let tasks = self.plan.graph.tasks.iter().zip(&self.plan.states);
            let tasks = tasks.filter(move |(task, _)| task.milestone == id);
            tasks.map(|(task, state)| task_item(known, &queue, task, state))
        };
        let milestones = &self.plan.graph.milestones;
        let mut sections: Vec<_> = milestones
            .iter()
            .map(|milestone| {
                let key = format!("milestone {}", milestone.id.0);
                section(key, &milestone.title, tasks_of(Some(milestone)))
            })
            .collect();
        let rest = match milestones.is_empty() {
            true => "Tasks",
            false => "Without a milestone",
        };
        let other = known.other_work().map(|work| {
            let item = item(None, &work.title, &of_work(known, work), Some(work));
            (item, work.state == AssignmentState::Done)
        });
        let others = [
            section("rest".into(), rest, tasks_of(None)),
            section("other".into(), "Other work", other),
        ];
        let others = others.into_iter();
        sections.extend(others.filter(|one| !one.open.is_empty() || !one.finished.is_empty()));
        sections
    }
}

/// Puts something new in the place of what has the same ID, or at the end.
fn replace<T, Id: PartialEq>(all: &mut Vec<T>, new: T, id: impl Fn(&T) -> Id) {
    match all.iter_mut().find(|old| id(old) == id(&new)) {
        Some(old) => *old = new,
        None => all.push(new),
    }
}

/// The TUI has more about these below its row, but the page has only this.
fn note(note: Note<'_>) -> Need {
    let (words, title) = match note {
        Note::Commands => (
            "Allow commands",
            "This project has commands that you have not allowed. You can allow them in the TUI.",
        ),
        Note::Mistake(text) => ("Mistake in the settings", text),
        Note::Problem(text) => ("Problem", text),
    };
    Need {
        symbol: "!".into(),
        words: words.into(),
        title: title.into(),
        about: None,
    }
}

/// The items say whether they are finished.
fn section(key: String, title: &str, items: impl Iterator<Item = (Item, bool)>) -> Section {
    let (finished, open): (Vec<_>, Vec<_>) = items.partition(|(_, is_finished)| *is_finished);
    let items = |all: Vec<(Item, bool)>| all.into_iter().map(|(item, _)| item).collect();
    Section {
        key,
        title: title.into(),
        open: items(open),
        finished: items(finished),
    }
}

fn task_item(known: Known<'_>, queue: &Queue, task: &Task, now: &TaskState) -> (Item, bool) {
    let state = of_task(known, queue, task, now);
    let item = item(Some(task), &task.title, &state, known.work_on(task.id));
    (item, now.progress == Progress::Satisfied)
}

fn item(task: Option<&Task>, title: &str, state: &State, work: Option<&Assignment>) -> Item {
    Item {
        task: task.map(|task| task.id),
        work: work.map(|work| work.id),
        title: title.into(),
        symbol: state.symbol().into(),
        words: state.words(),
    }
}

impl From<needs::About> for About {
    fn from(about: needs::About) -> Self {
        match about {
            needs::About::Proposal(id) => Self::Proposal { id },
            needs::About::Question(id) => Self::Question { id },
            needs::About::Idea(id) => Self::Idea { id },
            needs::About::Work(id) => Self::Work { id },
        }
    }
}

#[cfg(test)]
mod tests;
