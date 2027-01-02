//! What needs the user, and how it is called. Every client shows the same in NEEDS YOU.

use crate::assignment::{
    AssignmentId, AssignmentState, Question, is_with_architect, is_with_planner, title_of,
};
use crate::graph::ProposalId;
use crate::idea::{self, IdeaId, IdeaSummary};
use crate::known::Known;
use crate::project::Project;
use crate::question::{self, Part, QuestionId};
use crate::times;

/// How many characters of a question of the planner are its name.
const TITLE: usize = 60;

/// What the user has to decide about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Proposal,
    /// Of the planner.
    PlannerQuestion,
    /// All questions of an idea.
    IdeaQuestion,
    /// Of an idea, which the user can put into the plan.
    IdeaDraft,
    /// Of a worker.
    Question,
    /// Of a worker, before it changes anything.
    Approach,
    Review,
    Failure,
}

impl Kind {
    /// The symbol of its state.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::PlannerQuestion | Self::IdeaQuestion | Self::Question => "?",
            Self::Proposal | Self::IdeaDraft | Self::Approach | Self::Review => "\u{25c6}",
            Self::Failure => "\u{2717}",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Proposal => "New plan",
            Self::PlannerQuestion => "Planner",
            Self::IdeaQuestion => "Idea",
            Self::IdeaDraft => "Draft",
            Self::Question => "Answer",
            Self::Approach => "Approach",
            Self::Review => "Review",
            Self::Failure => "Failed",
        }
    }
}

/// What a decision is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Proposal(ProposalId),
    /// Of the planner.
    Question(QuestionId),
    Idea(IdeaId),
    Work(AssignmentId),
}

/// Something that the user has to decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub kind: Kind,
    pub title: String,
    pub about: About,
    /// Since when it waits, in milliseconds since the Unix epoch. Nothing if that is not known.
    pub since: Option<i64>,
}

/// Everything that waits for a decision of the user, most important first. Paused work is put
/// aside, so it is not there, and neither is what the architect decides now. The questions are those of the planner, and the ideas can have any
/// order.
pub fn decisions<'a>(
    known: Known<'_>,
    questions: &[Question],
    ideas: impl IntoIterator<Item = &'a IdeaSummary>,
) -> Vec<Need> {
    let ideas: Vec<_> = ideas.into_iter().collect();
    let mut decisions = possible_decisions(known, questions, ideas.iter().copied());
    decisions.retain(|one| match one.about {
        About::Proposal(id) => {
            let state = known.plan.with_architect(id);
            state.is_none_or(|state| state.deciding_since().is_none())
        }
        About::Question(id) => {
            let mut questions = questions.iter().filter(|question| question.id == id);
            questions.all(|question| question.with_architect_since().is_none())
        }
        About::Idea(id) if one.kind == Kind::IdeaQuestion => {
            let mut ideas = ideas.iter().filter(|idea| idea.id == id);
            ideas.any(|idea| idea.needs_answer())
        }
        About::Idea(_) => true,
        About::Work(id) => {
            let mut works = known.assignments.iter().filter(|work| work.id == id);
            let is_decided = one.kind == Kind::Question && works.any(is_with_architect);
            !is_decided && !known.is_put_aside(id)
        }
    });
    decisions
}

/// The same with paused work and what the architect decides, about which the user can decide, too.
pub fn possible_decisions<'a>(
    known: Known<'_>,
    questions: &[Question],
    ideas: impl IntoIterator<Item = &'a IdeaSummary>,
) -> Vec<Need> {
    let proposals = known.plan.proposals.iter().map(|proposal| Need {
        kind: Kind::Proposal,
        title: proposal.reason.lines().next().unwrap_or_default().into(),
        about: About::Proposal(proposal.id),
        since: proposal.created_at,
    });
    let mut decisions: Vec<_> = proposals.collect();
    decisions.extend(questions.iter().map(|question| Need {
        kind: Kind::PlannerQuestion,
        title: title(&question.parts),
        about: About::Question(question.id),
        since: question.since,
    }));

    // The conversation may not have been read, so only the number of its questions is known.
    let [ideas, _] = idea::ordered(ideas, |idea| idea);
    let asking = ideas.iter().filter(|idea| idea.open_questions > 0);
    decisions.extend(asking.map(|idea| Need {
        kind: Kind::IdeaQuestion,
        title: idea.name(),
        about: About::Idea(idea.id),
        since: idea.asked_since,
    }));
    let drafted = ideas.iter().filter(|idea| idea.draft_waits());
    decisions.extend(drafted.map(|idea| Need {
        kind: Kind::IdeaDraft,
        title: idea.name(),
        about: About::Idea(idea.id),
        since: idea.drafted_at,
    }));
    for (kind, state) in [
        (Kind::Question, AssignmentState::NeedsInput),
        (Kind::Review, AssignmentState::InReview),
        (Kind::Failure, AssignmentState::Failed),
    ] {
        let waiting = known.assignments.iter();
        let waiting = waiting.filter(|a| a.state == state && !is_with_planner(a));
        decisions.extend(waiting.map(|work| {
            let kind = match work.waiting_approach() {
                Some(_) => Kind::Approach,
                None => kind,
            };
            Need {
                kind,
                title: title_of(work),
                about: About::Work(work.id),
                since: times::since(work),
            }
        }));
    }
    decisions
}

/// Something about the whole project that needs the user. It comes before the decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note<'a> {
    /// There are commands that the user has not allowed.
    Commands,
    /// The first mistake in the settings.
    Mistake(&'a str),
    /// Why new work cannot start.
    Problem(&'a str),
}

/// The notes in the order in which they are shown.
pub fn notes(project: Option<&Project>) -> Vec<Note<'_>> {
    let Some(project) = project else {
        return Vec::new();
    };
    let commands = (!project.untrusted.is_empty()).then_some(Note::Commands);
    let mistake = project.mistakes.first().map(|text| Note::Mistake(text));
    let problem = project.problem.as_deref().map(Note::Problem);
    [commands, mistake, problem].into_iter().flatten().collect()
}

/// How a question of the planner is called.
pub fn title(parts: &[Part]) -> String {
    let title = question::title(parts);
    match title.char_indices().nth(TITLE) {
        None => title,
        Some(_) => title.chars().take(TITLE - 1).chain(['\u{2026}']).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assignment::{Pause, Respondent};
    use crate::graph::{Author, Graph, HandedOver, HandedOverState, Proposal};
    use crate::idea::IdeaState;
    use crate::known::tests::{assignment, planned};

    #[test]
    fn what_needs_the_user_has_an_order_and_leaves_out_what_does_not() {
        let mut kept = planned(&[]);
        kept.plan.proposals = vec![Proposal {
            id: ProposalId(1),
            author: Author::Planner,
            reason: "It is needed\nfor more".into(),
            causes: Vec::new(),
            created_at: None,
            edits: Vec::new(),
            revision: 1,
            result: Ok(Graph::default()),
        }];
        let question = |id| Question::new(QuestionId(id), vec![Part::new("**Which?**", &[])]);
        let mut with_planner = assignment(4, AssignmentState::NeedsInput);
        with_planner.question = Some(Question {
            waits_for: Respondent::Planner,
            ..question(8)
        });
        let mut paused = assignment(5, AssignmentState::NeedsInput);
        paused.pause = Some(Box::new(Pause {
            by: Author::User,
            reason: None,
            since: None,
        }));
        kept.assignments = vec![
            assignment(1, AssignmentState::Failed),
            assignment(2, AssignmentState::InReview),
            assignment(3, AssignmentState::NeedsInput),
            with_planner,
            paused,
            assignment(6, AssignmentState::Running),
        ];
        let idea = |id, open_questions, state| IdeaSummary {
            id: IdeaId(id),
            title: String::new(),
            state,
            was_planned: false,
            created_at: 0,
            changed_at: 0,
            open_questions,
            questions_with_architect: 0,
            has_draft: true,
            is_working: false,
            problem: None,
            architect_since: None,
            asked_since: None,
            drafted_at: None,
            decisions: 0,
        };
        let ideas = [
            idea(1, 0, IdeaState::Open),
            idea(2, 1, IdeaState::Open),
            idea(3, 1, IdeaState::Closed),
            idea(4, 1, IdeaState::Open),
        ];
        let shown = |needs: Vec<Need>| {
            let texts = needs.into_iter().map(|need| {
                let kind = need.kind;
                format!("{} {}: {}", kind.symbol(), kind.words(), need.title)
            });
            texts.collect::<Vec<_>>()
        };
        let mut expected = vec![
            "\u{25c6} New plan: It is needed",
            "? Planner: Which?",
            "? Idea: Idea 4",
            "? Idea: Idea 2",
            "\u{25c6} Draft: Idea 1",
            "? Answer: Task 3",
            "\u{25c6} Review: Task 2",
            "\u{2717} Failed: Task 1",
        ];
        let questions = [question(7)];
        assert_eq!(shown(decisions(kept.known(), &questions, &ideas)), expected);
        expected.insert(6, "? Answer: Task 5");
        let all = possible_decisions(kept.known(), &questions, &ideas);
        assert_eq!(shown(all), expected);
    }

    #[test]
    fn what_the_architect_decides_does_not_need_the_user_until_it_gives_it_back() {
        let deciding = || Some(HandedOverState::Deciding { since: 5 });
        let question = |id| Question::new(QuestionId(id), vec![Part::new("Which?", &[])]);
        let mut kept = planned(&[]);
        kept.plan.proposals = vec![Proposal {
            id: ProposalId(1),
            author: Author::Planner,
            reason: "It is needed".into(),
            causes: Vec::new(),
            created_at: None,
            edits: Vec::new(),
            revision: 1,
            result: Ok(Graph::default()),
        }];
        let mut asking = assignment(3, AssignmentState::NeedsInput);
        asking.question = Some(question(7));
        kept.assignments = vec![asking];
        // The planner and a worker ask questions with the same number.
        let mut questions = [question(7), question(8)];
        let idea = |id, questions_with_architect| IdeaSummary {
            id: IdeaId(id),
            title: String::new(),
            state: IdeaState::Open,
            was_planned: false,
            created_at: 0,
            changed_at: 0,
            open_questions: 2,
            questions_with_architect,
            has_draft: false,
            is_working: false,
            problem: None,
            architect_since: None,
            asked_since: None,
            drafted_at: None,
            decisions: 0,
        };
        let ideas = [idea(1, 1), idea(2, 2)];
        let about = |needs: Vec<Need>| needs.into_iter().map(|one| one.about).collect::<Vec<_>>();
        let all = [
            About::Proposal(ProposalId(1)),
            About::Question(QuestionId(7)),
            About::Question(QuestionId(8)),
            About::Idea(IdeaId(2)),
            About::Idea(IdeaId(1)),
            About::Work(AssignmentId(3)),
        ];

        kept.plan.handed_over = vec![HandedOver {
            proposal: ProposalId(1),
            state: HandedOverState::Deciding { since: 5 },
        }];
        questions[0].handed_over = deciding();
        kept.assignments[0].question.as_mut().unwrap().handed_over = deciding();
        let left = about(decisions(kept.known(), &questions, &ideas));
        assert_eq!(left, [all[2], all[4]]);
        let possible = about(possible_decisions(kept.known(), &questions, &ideas));
        assert_eq!(possible, all);

        kept.plan.handed_over[0].state = HandedOverState::LeftToUser {
            advice: "Ask".into(),
        };
        let failed = || Some(HandedOverState::Failed { why: "x".into() });
        questions[0].handed_over = failed();
        kept.assignments[0].question.as_mut().unwrap().handed_over = failed();
        let back = about(decisions(kept.known(), &questions, &ideas));
        assert_eq!(back, [all[0], all[1], all[2], all[4], all[5]]);
    }
}
