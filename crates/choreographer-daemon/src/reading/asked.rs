//! The questions and approaches of a project, and what connected agents decided about them.

use super::overview::cannot_start;
use super::{ANSWER, Answer, TITLE, short};
use crate::planner::date;
use crate::server::State;
use crate::store::{About, Asked, AskedFilter, StoredProject};
use crate::{Result, text};
use choreographer_core::asked::{AskedState, Origin, StateFilter};
use choreographer_core::assignment::Respondent;
use choreographer_core::graph::listed;
use choreographer_core::question::{describe, write_some};
use choreographer_core::recommended::{Decision, Recommendation};
use choreographer_core::settled::{Settled, SettledBy, SettledId, Subject, Work};

impl State {
    pub(super) fn read_questions(
        &self,
        project: &StoredProject,
        wanted: AskedFilter,
    ) -> Result<Answer> {
        let found = self.store.asked_in(project.id, wanted)?;
        let is_open = wanted.state == StateFilter::default();
        let which = if is_open { "open " } else { "" };
        let mut head = match found.len() {
            0 => format!("There are no {which}questions or approaches that fit."),
            count => format!("Found {count} {which}questions and approaches, the newest first."),
        };
        if is_open {
            head += " Settled ones are left out, unless you name a state.";
        }
        if let Some(why) = cannot_start(self.view(project)?.state) {
            head += &format!(" This also counts for what follows after an answer: {why}");
        }
        let entries: Vec<_> = found.iter().map(entry).collect();
        Ok(Answer {
            head,
            body: entries.join("\n\n"),
        })
    }

    /// As many decisions as fit into one answer. The user's list of unread ones stays as it is.
    pub(super) fn read_decisions(
        &self,
        project: &StoredProject,
        before: Option<SettledId>,
    ) -> Result<Answer> {
        let page = self.store.settled_by_connected(project.id, before)?;
        let (mut entries, mut length, mut last) = (Vec::new(), 0, None);
        for settled in &page.entries {
            let entry = decision(settled);
            length += entry.chars().count() + 2;
            // A single one that is longer is cut like other answers.
            if last.is_some() && length > ANSWER {
                break;
            }
            entries.push(entry);
            last = Some(settled.id);
        }
        let head = match last {
            None if before.is_some() => "There are no older decisions of connected agents.".into(),
            None => "Connected agents have not decided anything in this project.".into(),
            Some(last) if page.has_more || entries.len() < page.entries.len() => format!(
                "Decisions of connected agents, the newest first. There are older ones: to read \
                 them, call it again with before: {}",
                last.0
            ),
            Some(_) => "Decisions of connected agents, the newest first. There are no older \
                        ones."
                .into(),
        };
        Ok(Answer {
            head,
            body: entries.join("\n\n"),
        })
    }
}

/// The state in words, with who has it if it is open.
pub(crate) fn state_of(asked: &Asked) -> &'static str {
    match asked.state {
        AskedState::Open => match asked.waits_for {
            Respondent::Planner => {
                "open. The planner has it now, and can answer it or pass it on to the user"
            }
            Respondent::User => "open. It waits for the user",
        },
        AskedState::Answered => "answered",
        AskedState::Approved => "approved",
        AskedState::Commented => "commented, so the worker had to show another version",
        AskedState::Dismissed => "dismissed by the user without an answer",
        AskedState::Withdrawn => "withdrawn by the one who asked",
        AskedState::Closed => "closed without a decision, because its work or idea ended",
    }
}

pub(crate) fn entry(asked: &Asked) -> String {
    let (what, who) = match asked.id.origin() {
        Origin::Worker => ("a question of a worker", "The worker"),
        Origin::Planner => ("a question of the planner", "The planner"),
        Origin::Idea => ("a question in an idea", "The agent of the idea"),
        Origin::Approach => ("an approach of a worker", "The worker"),
    };
    let mut lines = vec![
        format!("## {}: {what}", asked.id),
        format!("State: {}", state_of(asked)),
        format!("Asked: {}", date(asked.at)),
    ];
    match &asked.about {
        About::Nothing => {}
        About::Work(work) => lines.push(name_of(work)),
        About::Idea { id, title } => {
            lines.push(format!("Idea {}: {}", id.0, short(title, TITLE)));
        }
    }
    let mut parts = vec![lines.join("\n")];
    if !asked.text.is_empty() {
        parts.push(asked.text.clone());
        if !asked.parts.is_empty() {
            parts.push("Its questions, which an approval has to answer:".into());
        }
    }
    parts.push(describe(&asked.parts, who));
    parts.extend(recommendation(asked));
    let from_connected = asked.from_connected.iter();
    parts.extend(from_connected.map(|one| from_agent(asked, one)));
    parts.extend(outcome(asked));
    parts.retain(|part| !part.is_empty());
    text::clean(&parts.join("\n\n"))
}

/// What the planner said when it passed a question on.
fn recommendation(asked: &Asked) -> Option<String> {
    let named = asked.recommended.iter().map(|one| match asked.parts.len() {
        1 => format!("option {}", one.option),
        _ => format!("option {} of question {}", one.option, one.question),
    });
    let named = named.collect::<Vec<_>>().join(", ");
    let reason = asked.recommendation.as_deref().unwrap_or_default().trim();
    let said = [named.as_str(), reason]
        .into_iter()
        .filter(|text| !text.is_empty());
    let said = said.collect::<Vec<_>>().join(". ");
    let start = "The planner passed it on to the user and recommends";
    (!said.is_empty()).then(|| format!("{start}: {said}"))
}

/// What a connected agent recommends, apart from what the planner said.
fn from_agent(asked: &Asked, one: &Recommendation) -> String {
    let by = SettledBy::Connected {
        name: one.agent.clone(),
    };
    let at = date(one.at);
    let mut lines = vec![format!("Recommended by {by} at {at}. This is no decision:")];
    lines.extend(one.advice.decision.map(|decision| match decision {
        Decision::Approve => "Approve it".into(),
        Decision::RequestChanges => "Request changes".into(),
    }));
    let answers = write_some(&asked.parts, &one.advice.answers).unwrap_or_default();
    lines.extend(labelled("What should be different", &one.advice.changes));
    lines.extend(labelled("Answer", &answers));
    lines.extend(labelled("Reason", &one.advice.reason));
    lines.join("\n")
}

/// What was decided, with who did it and why.
fn outcome(asked: &Asked) -> Option<String> {
    let decided = match asked.state {
        AskedState::Answered => "Answered",
        AskedState::Approved => "Approved",
        AskedState::Commented => "Commented",
        _ => return None,
    };
    let by = asked.by.as_ref();
    let by = by.map_or("somebody, it is not known who".into(), SettledBy::to_string);
    let at = asked.settled_at.map(|at| format!(" at {}", date(at)));
    let mut lines = vec![format!("{decided} by {by}{}.", at.unwrap_or_default())];
    lines.extend(labelled("Comment", &asked.comment));
    lines.extend(labelled("Answer", &asked.answer));
    lines.extend(labelled("Reason", &asked.reason));
    Some(lines.join("\n"))
}

fn decision(settled: &Settled) -> String {
    let about = settled.subject.asked();
    let about = about.map_or("finished work".into(), |asked| asked.to_string());
    let mut lines = vec![
        format!("## Decision {}, about {about}", settled.id.0),
        format!("{} by {}", date(settled.at), settled.by),
    ];
    match &settled.subject {
        Subject::WorkerQuestion { work, .. } => lines.push(name_of(work)),
        Subject::Approach {
            work,
            version,
            is_approved,
            comment,
        } => {
            lines.push(name_of(work));
            lines.push(match is_approved {
                true => format!("It approved version {version} of the approach."),
                false => format!("It requested changes of version {version} of the approach."),
            });
            lines.extend(labelled("Comment", comment));
        }
        Subject::PlannerQuestion { .. } => {}
        Subject::IdeaQuestion { idea, title, .. } => {
            lines.push(format!("Idea {}: {}", idea.0, short(title, TITLE)));
        }
        Subject::FinishedWork {
            work,
            commit,
            is_approved,
            changes,
        } => {
            lines.push(name_of(work));
            lines.push(match is_approved {
                true => format!("It approved commit {commit}."),
                false => format!("It requested changes of commit {commit}."),
            });
            lines.extend(labelled("Changes", changes));
        }
    }
    lines.extend(labelled("Question", &settled.question()));
    lines.extend(labelled("Answer", &settled.answer()));
    lines.extend(labelled("Reason", &settled.reason));
    text::clean(&lines.join("\n"))
}

fn labelled(label: &str, text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| format!("{label}: {text}"))
}

pub(super) fn name_of(work: &Work) -> String {
    let id = work.assignment.0;
    let title = short(&work.title, TITLE);
    match &*work.tasks {
        [] => format!("Assignment {id}"),
        [task] => format!("Task {}, assignment {id}: {title}", task.0),
        tasks => format!("Tasks {}, assignment {id}: {title}", listed(tasks)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::{connect, state};
    use crate::store::By;
    use choreographer_core::approach::ApproachSetting;
    use choreographer_core::assignment::{AssignmentId, RunEnd};
    use choreographer_core::graph::TaskId;
    use choreographer_core::protocol::{Speaker, WorkerCall};
    use choreographer_core::question::{self, Part, Pointer, QuestionId};
    use choreographer_core::usage::RunKind;

    const CODEX: By<'_> = By::Connected {
        name: "Codex",
        reason: "It is faster",
    };

    struct Setup {
        _temp: tempfile::TempDir,
        state: State,
        project: StoredProject,
    }

    impl Setup {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let (_, mut state) = state(temp.path());
            let project = state.store.project_at(temp.path()).unwrap();
            Self {
                _temp: temp,
                state,
                project,
            }
        }

        /// A worker that hands in a question or an approach.
        fn work(&mut self, call: &WorkerCall) -> AssignmentId {
            let (first, end) = match call {
                WorkerCall::SubmitApproach { .. } => {
                    (ApproachSetting::Always, RunEnd::ApproachSubmitted)
                }
                _ => (ApproachSetting::Never, RunEnd::Asked),
            };
            let store = &mut self.state.store;
            let id = store.add_task(self.project.id, "Task", "x", first).unwrap();
            let run = store.start_run(id, RunKind::Work).unwrap();
            store.end_run(run, &end, Some(call), None).unwrap();
            id
        }

        fn ask_as_worker(&mut self) -> (AssignmentId, QuestionId) {
            let id = self.work(&WorkerCall::AskQuestion { parts: parts() });
            let work = self.state.store.assignment(id).unwrap().shown;
            (id, work.question.unwrap().id)
        }

        fn ask_as_planner(&mut self) -> QuestionId {
            let asked = self.state.store.ask_user(self.project.id, &parts());
            QuestionId(asked.unwrap().id)
        }

        fn questions(&self, wanted: AskedFilter) -> String {
            let answer = self.state.read_questions(&self.project, wanted).unwrap();
            answer.part(0).unwrap()
        }

        fn open(&self) -> String {
            self.questions(AskedFilter::default())
        }

        fn in_state(&self, state: AskedState) -> String {
            self.questions(AskedFilter {
                state: StateFilter::Only(state),
                ..AskedFilter::default()
            })
        }
    }

    /// The text tries to control the terminal.
    fn parts() -> Vec<Part> {
        let arguments = serde_json::json!({ "questions": [{
            "question": "Which \u{1b}[31mside?",
            "multiple": true,
            "options": [
                { "title": "left", "explanation": "Shorter" },
                { "title": "right", "recommendation": "Safer" }
            ]
        }]});
        question::read(&arguments).unwrap()
    }

    fn has(text: &str, expected: &[&str]) {
        for one in expected {
            assert!(text.contains(one), "{one:?} is missing in:\n{text}");
        }
    }

    #[test]
    fn open_ones_of_each_origin_have_an_identifier_and_their_full_text() {
        let mut setup = Setup::new();
        let (work, worker) = setup.ask_as_worker();
        let planner = setup.ask_as_planner();
        let store = &mut setup.state.store;
        let idea = store.start_idea(setup.project.id, "Trains", &[]).unwrap();
        let asked = store.ask_in_idea(setup.project.id, idea, &parts());
        let in_idea = asked.unwrap().id;
        let approach = setup.work(&WorkerCall::SubmitApproach {
            text: "First the tests".into(),
            parts: parts(),
        });

        let text = setup.open();
        has(
            &text,
            &[
                "Found 4 open",
                &format!("## worker-{}: a question of a worker", worker.0),
                &format!("assignment {}: Task", work.0),
                &format!("## planner-{}: a question of the planner", planner.0),
                &format!("## idea-{in_idea}: a question in an idea"),
                &format!("Idea {}: Trains", idea.0),
                &format!("## approach-{}-1: an approach of a worker", approach.0),
                "First the tests\n\nIts questions",
                "Which side?\n\nPossible answers, of which several can be chosen:\n1. left\n   \
                 Shorter\n2. right\n   The worker recommends this: Safer",
                "only while the project is open in the TUI or the web app",
            ],
        );
        assert!(!text.contains('\u{1b}'));

        let _client = connect(&mut setup.state, setup.project.id);
        assert!(!setup.open().contains("New work cannot start"));

        let other = tempfile::tempdir().unwrap();
        setup.project = setup.state.store.project_at(other.path()).unwrap();
        has(&setup.open(), &["There are no open questions"]);
    }

    #[test]
    fn a_question_says_who_has_it_before_and_after_it_was_passed_on() {
        let mut setup = Setup::new();
        let store = &mut setup.state.store;
        // Only a project with a planner gives it the questions first.
        store.say(setup.project.id, Speaker::User, "Hello").unwrap();
        let (id, _) = setup.ask_as_worker();
        let before = setup.open();
        has(&before, &["The planner has it now"]);
        assert!(!before.contains("passed it on to the user and"), "{before}");

        let option = [Pointer {
            question: 1,
            option: 2,
        }];
        let store = &mut setup.state.store;
        store.pass_on(id, "It fits the plan", &option).unwrap();
        let expected = "recommends: option 2. It fits the plan";
        has(&setup.open(), &["It waits for the user", expected]);
    }

    #[test]
    fn settled_ones_are_found_by_state_origin_and_task_with_who_decided() {
        let mut setup = Setup::new();
        let (first, question) = setup.ask_as_worker();
        let (second, _) = setup.ask_as_worker();
        let (dismissed, withdrawn) = (setup.ask_as_planner(), setup.ask_as_planner());
        let project = setup.project.id;
        let store = &mut setup.state.store;
        let answer = [question::Answer::option(1)];
        store.answer(first, question, &answer, CODEX).unwrap();
        store.cancel(second).unwrap();
        store.dismiss(project, dismissed).unwrap();
        store.withdraw(project, withdrawn).unwrap();

        has(&setup.open(), &["There are no open questions"]);
        let answered = setup.in_state(AskedState::Answered);
        let by = "Answered by the connected agent \"Codex\" (not the user) at ";
        has(
            &answered,
            &["Found 1 ", by, "Answer: left", "Reason: It is faster"],
        );
        for (state, id) in [
            (AskedState::Dismissed, format!("planner-{}:", dismissed.0)),
            (AskedState::Withdrawn, format!("planner-{}:", withdrawn.0)),
            (AskedState::Closed, "worker-".into()),
        ] {
            has(&setup.in_state(state), &["Found 1 ", &id]);
        }
        let state = StateFilter::All;
        let of_worker = AskedFilter {
            origin: Some(Origin::Worker),
            state,
            ..AskedFilter::default()
        };
        has(&setup.questions(of_worker), &["Found 2 "]);
        let work = setup.state.store.assignment(first).unwrap();
        let task: Option<TaskId> = work.tasks.first().map(|task| task.id);
        let of_task = AskedFilter {
            task,
            state,
            ..AskedFilter::default()
        };
        let id = format!("worker-{}", question.0);
        has(&setup.questions(of_task), &["Found 1 ", &id]);
    }

    #[test]
    fn decisions_are_read_in_portions_and_stay_unread() {
        let mut setup = Setup::new();
        let project = setup.project.id;
        let mut ids = Vec::new();
        for _ in 0..3 {
            let asked = setup.ask_as_planner();
            // Two of them do not fit into one answer.
            let comment = "x".repeat(ANSWER / 2);
            let answer = [question::Answer {
                comment,
                ..question::Answer::option(2)
            }];
            let store = &mut setup.state.store;
            store
                .answer_planner(project, asked, &answer, CODEX)
                .unwrap();
            ids.push(asked);
        }
        let (mut before, mut found) = (None, Vec::new());
        loop {
            let answer = setup.state.read_decisions(&setup.project, before).unwrap();
            let text = answer.part(0).unwrap();
            has(
                &text,
                &[
                    "by the connected agent \"Codex\"",
                    "Question: Which side?",
                    "Answer: right\nComment: xx",
                    "Reason: It is faster",
                ],
            );
            let named = text
                .lines()
                .filter_map(|line| line.split_once("about planner-"));
            found.extend(named.map(|(_, id)| QuestionId(id.parse().unwrap())));
            let next = text.lines().next().unwrap().split_once("before: ");
            let Some((_, next)) = next else {
                break;
            };
            before = Some(SettledId(next.parse().unwrap()));
        }
        ids.reverse();
        assert_eq!(found, ids);
        assert_eq!(setup.state.store.unread_settled(project).unwrap(), 3);
    }
}
