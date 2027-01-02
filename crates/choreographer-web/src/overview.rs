//! What the page of a project shows: what needs the user, who works, and the tasks. The rules and
//! the words are those of the core, so that every client says the same.

use crate::board;
use crate::graph::mark;
use crate::handed_over;
use crate::ideas::Ideas;
use crate::map;
use crate::markdown;
use crate::messages::{
    About, Agent, Change, ChangeDetail, ChangeKind, Elapsed, Icon, Item, LimitWindow, Need,
    OpenApproach, OpenFailure, OpenProposal, OpenQuestion, OpenReview, Overview, QuestionOption,
    QuestionPart, Recommendation, Section, ToPage,
};
use crate::review;
use crate::settled::{self, Decisions};
use choreographer_core::approach::Approach;
use choreographer_core::assignment::{
    Assignment, AssignmentId, AssignmentState, Question, is_running, role_of, short_step_of,
};
use choreographer_core::cause::Cause;
use choreographer_core::graph::{
    self, Detail, Milestone, Progress, Proposal, ProposalId, Task, TaskId,
};
use choreographer_core::idea::IdeaId;
use choreographer_core::known::{Known, forget_replaced};
use choreographer_core::limits::{Left, Limits, Window};
use choreographer_core::needs::{self, Kind, Note};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Event, Opened, Plan, TaskState};
use choreographer_core::question::QuestionId;
use choreographer_core::queue::Queue;
use choreographer_core::state::{State, of_task, of_work};
use choreographer_core::times::{self, Time};
use choreographer_core::topic::{self, Adviser};
use choreographer_texts::web as texts;

/// What this keeps of an open project: first from [`Opened`], and then from the events.
pub struct Kept {
    project: Project,
    plan: Plan,
    assignments: Vec<Assignment>,
    /// Those of the planner.
    questions: Vec<Question>,
    ideas: Ideas,
    limits: Limits,
    decisions: Decisions,
}

/// What a page shows now. The parts are sent on their own, because the tasks are many and rarely
/// change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The project, the list of all projects, or what is wrong.
    first: ToPage,
    /// Nothing if the project is not open. The same for the others.
    limits: Option<ToPage>,
    decisions: Option<ToPage>,
    /// Also of a stopped project, as long as the daemon has not ended since.
    ideas: Option<ToPage>,
    idea_work: Option<ToPage>,
    questions: Option<ToPage>,
    proposals: Option<ToPage>,
    approaches: Option<ToPage>,
    reviews: Option<ToPage>,
    failures: Option<ToPage>,
    tasks: Option<ToPage>,
    board: Option<ToPage>,
    /// Only a few bytes, because the pages that show the graph read it on their own.
    graph: Option<ToPage>,
    /// All work of the open project, which no page gets.
    works: Vec<AssignmentId>,
    /// All that wait for the user.
    proposal_ids: Vec<ProposalId>,
}

impl From<ToPage> for Shown {
    fn from(first: ToPage) -> Self {
        Self {
            first,
            limits: None,
            decisions: None,
            ideas: None,
            idea_work: None,
            questions: None,
            proposals: None,
            approaches: None,
            reviews: None,
            failures: None,
            tasks: None,
            board: None,
            graph: None,
            works: Vec::new(),
            proposal_ids: Vec::new(),
        }
    }
}

impl Shown {
    /// The parts that a page does not have yet, if this is the last that it got.
    pub fn new_since(&self, last: Option<&Self>) -> impl Iterator<Item = &ToPage> {
        let first = Some(&self.first).filter(|first| last.is_none_or(|last| last.first != **first));
        let changed = |part: fn(&Self) -> Option<&ToPage>| {
            let had = last.and_then(part);
            part(self).filter(|part| had != Some(*part))
        };
        let limits = changed(|shown| shown.limits.as_ref());
        let settled = changed(|shown| shown.decisions.as_ref());
        let ideas = changed(|shown| shown.ideas.as_ref());
        let idea_work = changed(|shown| shown.idea_work.as_ref());
        // The page looks for these as soon as the project says that they are there or over.
        let questions = changed(|shown| shown.questions.as_ref());
        let proposals = changed(|shown| shown.proposals.as_ref());
        let approaches = changed(|shown| shown.approaches.as_ref());
        let reviews = changed(|shown| shown.reviews.as_ref());
        let failures = changed(|shown| shown.failures.as_ref());
        let tasks = changed(|shown| shown.tasks.as_ref());
        let board = changed(|shown| shown.board.as_ref());
        let graph = changed(|shown| shown.graph.as_ref());
        let decisions = [questions, proposals, approaches, reviews, failures]
            .into_iter()
            .flatten();
        // It says why an approach is over.
        settled
            .into_iter()
            .chain(ideas)
            .chain(idea_work)
            .chain(decisions)
            .chain(limits)
            .chain(first)
            .chain(tasks)
            .chain(board)
            .chain(graph)
    }

    /// What NEEDS YOU has. Nothing if the project is not open.
    pub fn needs(&self) -> Option<&[Need]> {
        match &self.first {
            ToPage::Project { overview, .. } => Some(&overview.as_ref()?.needs),
            _ => None,
        }
    }

    /// What the architect decides now. Nothing if the project is not open.
    pub fn with_architect(&self) -> Option<&[Need]> {
        match &self.first {
            ToPage::Project { overview, .. } => Some(&overview.as_ref()?.with_architect),
            _ => None,
        }
    }

    /// The project, unless a problem took its place.
    pub fn project(&self) -> Option<&Project> {
        match &self.first {
            ToPage::Project { project, .. } => Some(project),
            _ => None,
        }
    }

    /// As [`ToPage::Limits`]. Nothing if the project is not open.
    pub fn limits(&self) -> Option<&ToPage> {
        self.limits.as_ref()
    }

    /// Whether this work is part of the project, as far as the server knows now.
    pub fn has_work(&self, work: AssignmentId) -> bool {
        self.works.contains(&work)
    }

    /// Whether this work is part of the project and has failed, as far as the server knows now.
    pub fn has_failed(&self, work: AssignmentId) -> bool {
        matches!(&self.failures, Some(ToPage::Failures { failures })
            if failures.iter().any(|one| one.work == work))
    }

    /// The same for a proposal that waits for the user.
    pub fn has_proposal(&self, proposal: ProposalId) -> bool {
        self.proposal_ids.contains(&proposal)
    }
}

impl Kept {
    pub fn new(opened: Opened) -> Self {
        Self {
            project: opened.project,
            plan: opened.plan,
            assignments: opened.assignments,
            questions: opened.questions,
            ideas: Ideas::new(opened.ideas),
            limits: opened.limits,
            decisions: Decisions::new(opened.unread_settled),
        }
    }

    /// Whether connected agents decided something, if that is known.
    pub fn has_decisions(&self) -> bool {
        self.decisions.has_any
    }

    pub fn with_decisions(mut self, has_any: bool) -> Self {
        self.decisions.has_any |= has_any;
        self
    }

    pub fn has_idea(&self, idea: IdeaId) -> bool {
        self.ideas.has(idea)
    }

    /// When the architect was asked what it has not answered yet, about this idea or by the planner.
    pub fn architect_since(&self, idea: Option<IdeaId>) -> Option<i64> {
        match idea {
            Some(id) => self.ideas.find(id)?.architect_since,
            None => self.project.architect_since,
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
            Event::LimitsChanged { limits } => self.limits = limits,
            Event::SettledChanged { unread } => self.decisions.change(unread),
            event => return self.ideas.apply(&event),
        }
        true
    }

    pub fn shown(&self) -> Shown {
        let project = Box::new(self.project.clone());
        let ideas = Some(self.ideas.list(&self.plan));
        let idea_work = Some(self.ideas.work(&self.project.path));
        if self.project.state == ProjectState::Stopped {
            let overview = None;
            return Shown {
                ideas,
                idea_work,
                ..ToPage::Project { project, overview }.into()
            };
        }
        let overview = Some(Overview {
            needs: self.needs(),
            with_architect: self.with_architect(),
            agents: self.agents(),
        });
        let questions = self.open_questions();
        let waiting = &self.plan.proposals;
        let proposals = waiting.iter().map(|one| self.open_proposal(one)).collect();
        let approaches = self.open_approaches();
        let reviews = self.open_reviews();
        let failures = self.open_failures();
        let sections = self.sections();
        Shown {
            first: ToPage::Project { project, overview },
            limits: Some(ToPage::Limits {
                windows: self.limits.known().map(limit_window).collect(),
            }),
            decisions: Some(self.settled()),
            ideas,
            idea_work,
            questions: Some(ToPage::Questions { questions }),
            proposals: Some(ToPage::Proposals { proposals }),
            approaches: Some(ToPage::Approaches { approaches }),
            reviews: Some(ToPage::Reviews { reviews }),
            failures: Some(ToPage::Failures { failures }),
            tasks: Some(ToPage::Tasks { sections }),
            board: Some(board::arrange(self.known())),
            graph: Some(ToPage::GraphMark {
                mark: mark(&self.plan),
            }),
            works: self.assignments.iter().map(|work| work.id).collect(),
            proposal_ids: waiting.iter().map(|one| one.id).collect(),
        }
    }

    fn settled(&self) -> ToPage {
        let Decisions {
            unread,
            has_any,
            mark,
        } = self.decisions;
        let approaches = self.assignments.iter().filter_map(settled::decided);
        ToPage::Decisions {
            unread,
            has_any,
            mark,
            approaches: approaches.collect(),
        }
    }

    pub fn known(&self) -> Known<'_> {
        Known {
            project: Some(&self.project),
            plan: &self.plan,
            assignments: &self.assignments,
        }
    }

    fn needs(&self) -> Vec<Need> {
        let notes = needs::notes(Some(&self.project)).into_iter().map(note);
        let decisions = needs::decisions(self.known(), &self.questions, self.ideas.all());
        let decisions = decisions.into_iter().map(|need| self.shown_need(need));
        notes.chain(decisions).collect()
    }

    fn shown_need(&self, need: needs::Need) -> Need {
        let work = self.work_of(&need, need.kind);
        Need {
            icon: need.kind.into(),
            words: need.kind.words().into(),
            about: Some(self.about(&need)),
            tasks: work.map(|work| self.tasks_of(work)).unwrap_or_default(),
            // That of the need has the numbers of a group.
            title: work.map_or(need.title, |work| work.title.clone()),
            since: need.since,
        }
    }

    /// Also of paused work, because the architect decides about it, too.
    fn with_architect(&self) -> Vec<Need> {
        let possible = needs::possible_decisions(self.known(), &self.questions, &[]);
        let deciding = possible.into_iter().filter_map(|need| {
            let since = match need.about {
                needs::About::Proposal(id) => self.plan.with_architect(id)?.deciding_since()?,
                needs::About::Question(id) => self.question(None, id)?.with_architect_since()?,
                needs::About::Work(_) => self.asked_by_worker(&need)?.1.with_architect_since()?,
                needs::About::Idea(_) => return None,
            };
            let need = self.shown_need(need);
            Some(Need {
                since: Some(since),
                ..need
            })
        });
        deciding.collect()
    }

    /// An open question of the planner, or of the worker on this work.
    pub fn question(&self, work: Option<AssignmentId>, id: QuestionId) -> Option<&Question> {
        let question = match work {
            None => self.questions.iter().find(|one| one.id == id),
            Some(work) => {
                let mut works = self.assignments.iter();
                let asks =
                    |one: &&Assignment| one.id == work && one.state == AssignmentState::NeedsInput;
                works.find(asks)?.question.as_ref()
            }
        };
        question.filter(|one| one.id == id)
    }

    /// Since when the architect decides about this proposal, if it does.
    pub fn proposal_with_architect(&self, id: ProposalId) -> Option<i64> {
        self.plan.with_architect(id)?.deciding_since()
    }

    /// Whether to take back a proposal, or a question of the planner or a worker, stops more.
    fn stops_more(&self) -> bool {
        handed_over::stops_more(self.project.architect_since, self.with_architect().len())
    }

    /// What the page needs to find the thing that this is about.
    fn about(&self, need: &needs::Need) -> About {
        match need.about {
            needs::About::Proposal(id) => About::Proposal { id },
            needs::About::Question(id) => About::Question { work: None, id },
            needs::About::Idea(id) => About::Idea {
                id,
                has_draft: need.kind == Kind::IdeaDraft,
            },
            needs::About::Work(id) => {
                if let Some((_, question)) = self.asked_by_worker(need) {
                    let (work, id) = (Some(id), question.id);
                    About::Question { work, id }
                } else if let Some((_, approach)) = self.shown_by_worker(need) {
                    let version = approach.version;
                    About::Approach { id, version }
                } else if need.kind == Kind::Review {
                    About::Review { id }
                } else {
                    About::Work { id }
                }
            }
        }
    }

    /// The question of a worker with its work, if this is one, and not an approach or a review.
    fn asked_by_worker(&self, need: &needs::Need) -> Option<(&Assignment, &Question)> {
        let work = self.work_of(need, Kind::Question)?;
        Some((work, work.question.as_ref()?))
    }

    /// The same for an approach.
    fn shown_by_worker(&self, need: &needs::Need) -> Option<(&Assignment, &Approach)> {
        let work = self.work_of(need, Kind::Approach)?;
        Some((work, work.waiting_approach()?))
    }

    fn work_of(&self, need: &needs::Need, kind: Kind) -> Option<&Assignment> {
        let needs::About::Work(id) = need.about else {
            return None;
        };
        let mut works = self.assignments.iter();
        works.find(|work| work.id == id && need.kind == kind)
    }

    /// Those of the planner and of workers, also of paused ones: an answer to them counts too.
    fn open_questions(&self) -> Vec<OpenQuestion> {
        let planner = self.questions.iter();
        let stops_more = self.stops_more();
        let planner = planner.map(|one| open_question(None, Vec::new(), one, stops_more));
        let needs = needs::possible_decisions(self.known(), &[], &[]);
        let workers = needs.iter().filter_map(|need| {
            let (work, question) = self.asked_by_worker(need)?;
            let tasks = self.tasks_of(work);
            Some(open_question(Some(work), tasks, question, stops_more))
        });
        planner.chain(workers).collect()
    }

    /// Also those of paused work, like the questions.
    fn open_approaches(&self) -> Vec<OpenApproach> {
        let needs = needs::possible_decisions(self.known(), &[], &[]);
        let approaches = needs.iter().filter_map(|need| {
            let (work, approach) = self.shown_by_worker(need)?;
            Some(OpenApproach {
                work: work.id,
                version: approach.version,
                from: work.title.clone(),
                tasks: self.tasks_of(work),
                text: markdown::parse(&approach.text),
                advice: approach
                    .from_connected
                    .iter()
                    .map(settled::about_whole)
                    .collect(),
                parts: question_parts(Adviser::Worker, &approach.question()),
            })
        });
        approaches.collect()
    }

    /// All finished work that waits for the user.
    fn open_reviews(&self) -> Vec<OpenReview> {
        let needs = needs::possible_decisions(self.known(), &[], &[]);
        let works = needs
            .iter()
            .filter_map(|need| self.work_of(need, Kind::Review));
        let reviews = works.map(|work| review::open(work, self.tasks_of(work), &self.plan.graph));
        reviews.collect()
    }

    /// All work that has failed, also if it is paused.
    fn open_failures(&self) -> Vec<OpenFailure> {
        let needs = needs::possible_decisions(self.known(), &[], &[]);
        let works = needs
            .iter()
            .filter_map(|need| self.work_of(need, Kind::Failure));
        let failures = works.map(|work| OpenFailure {
            work: work.id,
            from: work.title.clone(),
            tasks: self.tasks_of(work),
            reason: markdown::parse(work.summary.as_deref().unwrap_or_default()),
        });
        failures.collect()
    }

    fn open_proposal(&self, proposal: &Proposal) -> OpenProposal {
        let (problem, mut changes) = match &proposal.result {
            Ok(next) => {
                let differences = self.plan.graph.differences(next);
                (None, differences.iter().map(change).collect())
            }
            Err(problem) => (Some(problem.clone()), Vec::new()),
        };
        changes.sort_by_key(|change: &Change| change.kind);
        OpenProposal {
            id: proposal.id,
            who: proposal.author.proposes().into(),
            reason: markdown::parse(&proposal.reason),
            causes: proposal.causes.iter().map(Cause::words).collect(),
            revision: proposal.revision,
            problem,
            changes,
            architect: handed_over::shown(self.plan.with_architect(proposal.id), self.stops_more()),
        }
    }

    /// The tasks that this work is about. Other work has none.
    fn tasks_of(&self, work: &Assignment) -> Vec<TaskId> {
        if work.group.is_empty() {
            return self.known().task_of(work.id).into_iter().collect();
        }
        work.group.iter().map(|member| member.task).collect()
    }

    fn agents(&self) -> Vec<Agent> {
        let running = self.assignments.iter().filter(|work| is_running(work));
        let mut agents: Vec<_> = running.map(|work| self.agent(work)).collect();
        let of_planner = |name: &str, icon, does| Agent {
            icon,
            tasks: Vec::new(),
            name: name.into(),
            does,
            work: None,
            task: None,
            steps: None,
            time: None,
        };
        let works = || ((&State::Working).into(), State::Working.words());
        if self.project.planning {
            let (icon, does) = works();
            agents.push(of_planner(texts::conversation::PLANNER, icon, does));
        }
        if self.project.architect_since.is_some() {
            // Otherwise nobody knows whether it has started.
            let thinks = self.project.state.may_start_runs() && self.project.problem.is_none();
            let (icon, does) = match thinks {
                true => works(),
                false => (Icon::WaitsForTurn, "has not answered yet".into()),
            };
            agents.push(of_planner(texts::conversation::ARCHITECT, icon, does));
        }
        agents
    }

    fn agent(&self, work: &Assignment) -> Agent {
        let state = of_work(self.known(), work);
        let tasks = self.tasks_of(work);
        let name = match tasks.is_empty() {
            true => format!("{} {}", work.title, role_of(work)),
            false => role_of(work).into(),
        };
        let does = match short_step_of(work) {
            Some(_) if state == State::WorkPausing => state.words(),
            Some(step) if state.is_adapting() => format!("{}: {step}", state.words()),
            Some(step) => step,
            None => state.words(),
        };
        let steps = map::steps_of(work).filter(|_| state != State::WorkPausing);
        Agent {
            icon: (&state).into(),
            tasks,
            name,
            does,
            work: Some(work.id),
            task: map::stop_of(&self.plan, work.id),
            steps,
            time: time(work),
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
                let key = map::key_of(Some(milestone.id));
                section(key, &milestone.title, tasks_of(Some(milestone)))
            })
            .collect();
        let rest = match milestones.is_empty() {
            true => texts::plan::TASKS,
            false => texts::plan::WITHOUT_MILESTONE,
        };
        let other = known.other_work().map(|work| {
            let time = time(work);
            let item = item(None, &work.title, &of_work(known, work), Some(work), time);
            (item, work.state == AssignmentState::Done)
        });
        let others = [
            section(map::key_of(None), rest, tasks_of(None)),
            section("other".into(), texts::plan::OTHER_WORK, other),
        ];
        let others = others.into_iter();
        sections.extend(others.filter(|one| !one.open.is_empty() || !one.finished.is_empty()));
        map::sketch(&self.plan, rest, &mut sections);
        sections
    }
}

fn limit_window((name, window): (&'static str, &Window)) -> LimitWindow {
    let left = window.left_until_reset();
    LimitWindow {
        name: name.into(),
        left: match left {
            Left::Percent(left) => Some(left),
            _ => None,
        },
        is_reached: left == Left::Reached,
        words: left.words(),
        level: left.level().into(),
        resets_at: window.resets_at.map(|at| at.saturating_mul(1000)),
        reported_at: window.reported_at,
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
        Note::Commands => (texts::status::ALLOW_COMMANDS, texts::status::ALLOW_IN_TUI),
        Note::Mistake(text) => (texts::status::MISTAKE_IN_SETTINGS, text),
        Note::Problem(text) => (texts::status::PROBLEM, text),
    };
    Need {
        icon: Icon::Warning,
        words: words.into(),
        tasks: Vec::new(),
        title: title.into(),
        about: None,
        since: None,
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
        sketches: Vec::new(),
        proposal: None,
    }
}

fn task_item(known: Known<'_>, queue: &Queue, task: &Task, now: &TaskState) -> (Item, bool) {
    let state = of_task(known, queue, task, now);
    let work = known.work_on(task.id);
    let time = times::work_on(known, task.id).and_then(time);
    let item = item(Some(task), &task.title, &state, work, time);
    (item, now.progress == Progress::Satisfied)
}

fn time(work: &Assignment) -> Option<Elapsed> {
    Time::of_work(work).map(Into::into)
}

fn item(
    task: Option<&Task>,
    title: &str,
    state: &State,
    work: Option<&Assignment>,
    time: Option<Elapsed>,
) -> Item {
    Item {
        task: task.map(|task| task.id),
        work: work.map(|work| work.id),
        title: title.into(),
        icon: state.into(),
        words: state.parts().into_iter().map(Into::into).collect(),
        time,
    }
}

/// Everything that the TUI shows of it, with its texts formatted.
fn change(difference: &graph::Difference) -> Change {
    let details = difference.below_title().map(|detail| match detail {
        Detail::Line(text) => ChangeDetail::Line { text: text.clone() },
        Detail::Text { name, text, old } => ChangeDetail::Text {
            name: name.map(Into::into),
            text: markdown::parse(text),
            old: markdown::parse(old),
        },
    });
    Change {
        kind: match difference.kind {
            graph::Kind::Added => ChangeKind::Added,
            graph::Kind::Changed => ChangeKind::Changed,
            graph::Kind::Removed => ChangeKind::Removed,
        },
        task: difference.task,
        title: difference.title.clone(),
        details: details.collect(),
    }
}

/// Without work, it is of the planner.
fn open_question(
    work: Option<&Assignment>,
    tasks: Vec<TaskId>,
    question: &Question,
    stops_more: bool,
) -> OpenQuestion {
    let asks = match work {
        Some(_) => Adviser::Worker,
        None => Adviser::Planner,
    };
    OpenQuestion {
        work: work.map(|work| work.id),
        id: question.id,
        from: work.map_or(texts::conversation::PLANNER.into(), |work| {
            work.title.clone()
        }),
        tasks,
        parts: question_parts(asks, question),
        architect: handed_over::shown(question.handed_over.as_ref(), stops_more),
    }
}

/// One of the agent of an idea.
pub fn idea_question(question: &Question, stops_more: bool) -> OpenQuestion {
    OpenQuestion {
        work: None,
        id: question.id,
        from: texts::conversation::AGENT_OF_IDEA.into(),
        tasks: Vec::new(),
        parts: question_parts(Adviser::Agent, question),
        architect: handed_over::shown(question.handed_over.as_ref(), stops_more),
    }
}

/// With their texts formatted, and what is recommended by whom.
fn question_parts(asks: Adviser, question: &Question) -> Vec<QuestionPart> {
    let format = |text: Option<String>| markdown::parse(&text.unwrap_or_default());
    let recommendation = |mark: topic::Mark| Recommendation {
        who: mark.by.recommends().into(),
        reason: format(mark.reason),
    };
    let option = |option: topic::Item| QuestionOption {
        title: markdown::parse(&option.title),
        explanation: format(option.explanation),
        recommendations: option.marks.into_iter().map(recommendation).collect(),
        advice: option.advice.iter().map(settled::advice).collect(),
    };
    let topics = topic::topics(asks, question).into_iter();
    let parts = topics.map(|topic| QuestionPart {
        text: markdown::parse(&topic.question),
        note: topic.note.map(recommendation),
        advice: topic.advice.iter().map(settled::advice).collect(),
        options: topic.options.into_iter().map(option).collect(),
        multiple: topic.multiple,
    });
    parts.collect()
}

#[cfg(test)]
mod tests;
