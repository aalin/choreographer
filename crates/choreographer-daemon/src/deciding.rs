//! Connected agents answer questions and decide about approaches, if the user permits it. The store
//! does not know the permissions, nor who has a worker's question, so both are checked here.

use crate::reading::cannot_start;
use crate::server::State;
use crate::store::{About, Asked, By};
use crate::{Error, Result, text};
use choreographer_core::asked::{AskedId, AskedState, Origin};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Respondent};
use choreographer_core::permission::Permission;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::ApproachDecision;
use choreographer_core::question::Answer;
use choreographer_core::settled::SettledBy;

/// A connected agent that decides, and why it decides like this.
#[derive(Clone, Copy)]
pub(crate) struct Signature<'a> {
    /// It is clean.
    pub(crate) name: &'a str,
    pub(crate) reason: &'a str,
}

impl<'a> From<Signature<'a>> for By<'a> {
    fn from(Signature { name, reason }: Signature<'a>) -> Self {
        By::Connected { name, reason }
    }
}

/// What a connected agent wants to settle.
struct Wanted<'a> {
    state: AskedState,
    answers: &'a [Answer],
    /// What has to be different in an approach.
    changes: &'a str,
}

impl State {
    /// Answers a question in the name of a connected agent.
    pub(crate) fn answer_as_connected(
        &mut self,
        project: ProjectId,
        by: Signature<'_>,
        id: AskedId,
        answers: &[Answer],
    ) -> Result<String> {
        let permission = match id {
            AskedId::Worker(_) => Permission::AnswerWorkerQuestions,
            AskedId::Planner(_) => Permission::AnswerPlannerQuestions,
            AskedId::Idea(_) => Permission::AnswerIdeaQuestions,
            AskedId::Approach { .. } => {
                return Err(refused(&format!(
                    "{id} is an approach. Use decide_approach, which also takes the answers to \
                     its questions"
                )));
            }
        };
        self.require_permission(project, permission)?;
        let asked = self.asked_with(project, id)?;
        let wanted = Wanted {
            state: AskedState::Answered,
            answers,
            changes: "",
        };
        if let Some(told) = self.settled_before(&asked, by.name, &wanted)? {
            return Ok(told);
        }
        if asked.waits_for == Respondent::Planner {
            return Err(refused(
                "the planner has this question now. You can answer it only after the planner has \
                 passed it on to the user. wait_for_events tells you with passed_on when that \
                 happens",
            ));
        }
        let did = format!("{} answered", start(by.name));
        self.settle_question(project, &asked, answers, by.into(), &did)
            .map_err(not_saved)?;
        let hint = match &asked.about {
            About::Work(work) => self.why_work_waits(project, work.assignment)?,
            About::Nothing | About::Idea { .. } => self.why_nothing_starts(project)?,
        };
        self.settled_changed(project)?;
        let who = match id.origin() {
            Origin::Worker | Origin::Approach => "The worker",
            Origin::Planner => "The planner",
            Origin::Idea => "The agent of the idea",
        };
        let told = format!(
            "{id} is answered. {who} is told that the answer is from you, and not from the user."
        );
        Ok(with_hint(told, hint))
    }

    /// Answers a question in the place of the user, and tells the clients. `did` is for the log of
    /// the work.
    pub(crate) fn settle_question(
        &mut self,
        project: ProjectId,
        asked: &Asked,
        answers: &[Answer],
        by: By<'_>,
        did: &str,
    ) -> Result<()> {
        match (asked.id, &asked.about) {
            (AskedId::Worker(question), About::Work(work)) => {
                let work = work.assignment;
                self.store.answer(work, question, answers, by)?;
                self.assignment_changed(work, did)
            }
            (AskedId::Planner(question), _) => {
                let store = &mut self.store;
                let message = store.answer_planner(project, question, answers, by)?;
                self.questions_changed(project, message)
            }
            (AskedId::Idea(question), About::Idea { id: idea, .. }) => {
                self.answer_idea(project, *idea, question, answers, by)?;
                Ok(())
            }
            _ => unreachable!("the store names what each question is about"),
        }
    }

    /// Approves an approach or requests changes in the name of a connected agent.
    pub(crate) fn decide_as_connected(
        &mut self,
        project: ProjectId,
        by: Signature<'_>,
        id: AskedId,
        decision: ApproachDecision,
        changes: &str,
        answers: &[Answer],
    ) -> Result<String> {
        let AskedId::Approach {
            assignment,
            version,
        } = id
        else {
            return Err(refused(&format!(
                "{id} is a question and no approach. Use answer_question"
            )));
        };
        self.require_permission(project, Permission::ApproveApproaches)?;
        let asked = self.asked_with(project, id)?;
        let state = match decision {
            ApproachDecision::Approve => AskedState::Approved,
            ApproachDecision::RequestChanges => AskedState::Commented,
        };
        let has_changes = !text::clean(changes).trim().is_empty();
        match decision {
            ApproachDecision::Approve if has_changes => {
                return Err(refused(
                    "an approval cannot have `changes`, because the worker begins at once. Use \
                     the decision request_changes, or leave them out",
                ));
            }
            ApproachDecision::RequestChanges if !has_changes => {
                return Err(refused(
                    "say in `changes` what has to be different. The worker does not read the \
                     reason",
                ));
            }
            _ => {}
        }
        let wanted = Wanted {
            state,
            answers,
            changes,
        };
        if let Some(told) = self.settled_before(&asked, by.name, &wanted)? {
            return Ok(told);
        }
        let store = &mut self.store;
        let (what, next) = match decision {
            ApproachDecision::Approve => {
                (store.approve_approach(assignment, version, answers, by.into()))
                    .map_err(not_saved)?;
                ("approved the approach", "It does the work now.")
            }
            ApproachDecision::RequestChanges => {
                let commented =
                    store.comment_approach(assignment, version, changes, answers, by.into());
                commented.map_err(not_saved)?;
                (
                    "requested changes of the approach",
                    "It hands in a new version, which has to be decided again.",
                )
            }
        };
        self.assignment_changed(assignment, &format!("{} {what}", start(by.name)))?;
        self.settled_changed(project)?;
        let told = format!(
            "You {what} {id}. The worker is told that this is from you, and not from the user. \
             {next}"
        );
        Ok(with_hint(told, self.why_work_waits(project, assignment)?))
    }

    /// Why work that could go on does not start now. Nothing if it does.
    pub(crate) fn why_work_waits(
        &self,
        project: ProjectId,
        id: AssignmentId,
    ) -> Result<Option<&'static str>> {
        let work = self.store.assignment(id)?.shown;
        if work.state != AssignmentState::Queued {
            return Ok(None);
        }
        if work.pause.is_some() {
            return Ok(Some("The work is paused, and goes on after it is resumed."));
        }
        self.why_nothing_starts(project)
    }

    fn why_nothing_starts(&self, project: ProjectId) -> Result<Option<&'static str>> {
        let project = self.store.project(project)?;
        Ok(cannot_start(self.view(&project)?.state))
    }

    /// What this identifier names in the project.
    fn asked_with(&self, project: ProjectId, id: AskedId) -> Result<Asked> {
        self.store.asked_as(project, id)?.ok_or_else(|| {
            refused(&format!(
                "this project has no {id}. read_questions shows what waits for a decision"
            ))
        })
    }

    /// Fails if this does not wait any more. Returns what the agent is told if it repeats exactly
    /// its own decision.
    fn settled_before(
        &self,
        asked: &Asked,
        name: &str,
        wanted: &Wanted<'_>,
    ) -> Result<Option<String>> {
        let id = asked.id;
        if let Some((by, answers)) = self.store.settled_with(id)? {
            let is_own = matches!(&by, SettledBy::Connected { name: own } if own == name);
            if is_own
                && asked.state == wanted.state
                && comparable(&answers) == comparable(wanted.answers)
                && asked.comment.trim() == text::clean(wanted.changes).trim()
            {
                return Ok(Some(format!(
                    "Your decision about {id} was already recorded, so nothing happened again."
                )));
            }
        }
        if let AskedId::Approach {
            assignment,
            version,
        } = id
        {
            let newest = self.store.assignment(assignment)?.shown.approach;
            if let Some(newest) = newest.filter(|newest| newest.version != version) {
                let newest = AskedId::Approach {
                    assignment,
                    version: newest.version,
                };
                return Err(refused(&format!(
                    "{id} is outdated. The newest version is {newest}. Read it with \
                     read_questions before you decide about it"
                )));
            }
        }
        let by = asked.by.as_ref();
        let by = by.map_or("somebody, it is not known who".into(), SettledBy::to_string);
        let why = match asked.state {
            AskedState::Open => return Ok(None),
            AskedState::Answered => format!("{id} was already answered by {by}"),
            AskedState::Approved => format!("{id} was already approved by {by}"),
            AskedState::Commented => {
                format!(
                    "{by} already requested changes of {id}, and the worker writes a new version"
                )
            }
            AskedState::Dismissed => {
                format!("the user dismissed {id} without an answer, so it needs none any more")
            }
            AskedState::Withdrawn => {
                format!("the one who asked {id} has withdrawn it, so it needs no answer any more")
            }
            AskedState::Closed => {
                format!("{id} is closed, because its work or idea ended or does not wait any more")
            }
        };
        Err(refused(&format!(
            "{why}. The first decision counts. read_questions shows what still waits"
        )))
    }
}

/// Answers mean the same in any order, and with spaces around their texts.
fn comparable(answers: &[Answer]) -> Vec<(usize, Vec<usize>, String, String)> {
    let clean = |written: &str| text::clean(written).trim().to_owned();
    let answers = answers.iter().map(|answer| {
        let mut options = answer.options.clone();
        options.sort_unstable();
        let (own, comment) = (clean(&answer.own), clean(&answer.comment));
        (answer.question, options, own, comment)
    });
    let mut answers: Vec<_> = answers.collect();
    answers.sort();
    answers
}

/// How the log begins, for the user. An unverified name never stands alone.
pub(crate) fn start(name: &str) -> String {
    match name {
        "" => "A connected agent".into(),
        name => format!("{name}, a connected agent,"),
    }
}

pub(crate) fn with_hint(told: String, hint: Option<&str>) -> String {
    match hint {
        Some(hint) => format!("{told} {hint}"),
        None => told,
    }
}

pub(crate) fn refused(why: &str) -> Error {
    Error(format!("nothing was saved: {why}"))
}

/// The store writes for the user, too, and some of its errors end like this.
pub(crate) fn not_saved(error: Error) -> Error {
    refused(error.0.trim_end_matches(". Nothing was sent"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PROJECT_FILE;
    use crate::server::tests::{connect, state, write_earlier};
    use choreographer_core::approach::ApproachSetting;
    use choreographer_core::assignment::{Assignment, RunEnd};
    use choreographer_core::graph::{Author, TaskId};
    use choreographer_core::idea::Decider;
    use choreographer_core::project::Intent;
    use choreographer_core::protocol::{
        Command, ConnectedCall, IdeaCall, PlanCall, Reply, SignedCall, Speaker, WorkerCall,
    };
    use choreographer_core::question::{Part, QuestionId};
    use choreographer_core::settled::Subject;
    use choreographer_core::usage::RunKind;

    struct Setup {
        temp: tempfile::TempDir,
        state: State,
        project: ProjectId,
    }

    impl Setup {
        /// An open project in which the user has confirmed these permissions.
        fn new(permissions: &[Permission]) -> Self {
            let temp = tempfile::tempdir().unwrap();
            let (_, mut state) = state(temp.path());
            let project = state.store.project_at(temp.path()).unwrap().id;
            connect(&mut state, project);
            let lines = permissions
                .iter()
                .map(|one| format!("{} = true", one.key()));
            let lines: Vec<_> = lines.collect();
            let file = temp.path().join(PROJECT_FILE);
            write_earlier(&file, &format!("[mcp]\n{}", lines.join("\n")));
            for permission in permissions {
                let path = temp.path().to_owned();
                let permission = *permission;
                let confirm = Command::ConfirmPermission { path, permission };
                state.execute(1, confirm).unwrap();
            }
            Self {
                temp,
                state,
                project,
            }
        }

        fn work(&mut self, first: ApproachSetting) -> AssignmentId {
            let store = &mut self.state.store;
            store.add_task(self.project, "Task", "x", first).unwrap()
        }

        /// Ends a turn of the worker with this call.
        fn turn(&mut self, id: AssignmentId, call: &WorkerCall) {
            let end = match call {
                WorkerCall::SubmitApproach { .. } => RunEnd::ApproachSubmitted,
                _ => RunEnd::Asked,
            };
            let store = &mut self.state.store;
            let run = store.start_run(id, RunKind::Work).unwrap();
            store.end_run(run, &end, Some(call), None).unwrap();
        }

        /// The work and its question.
        fn ask(&mut self) -> (AssignmentId, AskedId) {
            let id = self.work(ApproachSetting::Never);
            self.turn(id, &WorkerCall::AskQuestion { parts: parts() });
            (id, AskedId::Worker(self.shown(id).question.unwrap().id))
        }

        /// The work and the first version of its approach.
        fn approach(&mut self) -> (AssignmentId, AskedId) {
            let id = self.work(ApproachSetting::Always);
            self.turn(id, &approach());
            (id, version(id, 1))
        }

        fn shown(&self, id: AssignmentId) -> Assignment {
            self.state.store.assignment(id).unwrap().shown
        }

        fn prompt(&self, id: AssignmentId) -> String {
            self.state.store.assignment(id).unwrap().prompt
        }

        fn call(&mut self, agent: &str, call: SignedCall) -> Result<String> {
            let agent = agent.into();
            let command = Command::Connected {
                path: self.temp.path().into(),
                call: ConnectedCall::Signed { agent, call },
            };
            match self.state.execute(1, command)? {
                Reply::Text { text } => Ok(text),
                other => panic!("{other:?}"),
            }
        }

        fn answer(&mut self, agent: &str, question: AskedId, answers: &[Answer]) -> Result<String> {
            let call = SignedCall::AnswerQuestion {
                question,
                answers: answers.into(),
                reason: "It is faster".into(),
            };
            self.call(agent, call)
        }

        fn decide(
            &mut self,
            agent: &str,
            approach: AskedId,
            changes: &str,
            answers: &[Answer],
        ) -> Result<String> {
            let call = SignedCall::DecideApproach {
                approach,
                decision: match changes {
                    "" => ApproachDecision::Approve,
                    _ => ApproachDecision::RequestChanges,
                },
                reason: "It is faster".into(),
                changes: changes.into(),
                answers: answers.into(),
            };
            self.call(agent, call)
        }

        /// How many decisions are in the list of the user.
        fn settled(&self) -> usize {
            let page = self.state.store.settled_by_connected(self.project, None);
            page.unwrap().entries.len()
        }
    }

    fn parts() -> Vec<Part> {
        ["Which side?", "How fast?"]
            .map(|question| Part::new(question, &["left", "right"]))
            .into()
    }

    fn approach() -> WorkerCall {
        WorkerCall::SubmitApproach {
            text: "First the tests".into(),
            parts: parts(),
        }
    }

    fn version(assignment: AssignmentId, version: u32) -> AskedId {
        AskedId::Approach {
            assignment,
            version,
        }
    }

    fn both() -> [Answer; 2] {
        let second = Answer {
            question: 2,
            own: "slowly".into(),
            ..Answer::default()
        };
        [Answer::option(1), second]
    }

    fn assert_refused(result: Result<String>, expected: &str) {
        let error = result.unwrap_err().0;
        assert!(error.contains(expected), "{expected:?} is not in: {error}");
    }

    #[test]
    fn each_origin_needs_its_own_permission() {
        use Permission::{
            AnswerIdeaQuestions, AnswerPlannerQuestions, AnswerWorkerQuestions, ApproveApproaches,
        };
        let all = [
            AnswerWorkerQuestions,
            AnswerPlannerQuestions,
            AnswerIdeaQuestions,
            ApproveApproaches,
        ];
        for missing in all {
            let others: Vec<_> = all.into_iter().filter(|one| *one != missing).collect();
            let mut setup = Setup::new(&others);
            let refused = match missing {
                AnswerWorkerQuestions => {
                    let (_, id) = setup.ask();
                    setup.answer("Codex", id, &both())
                }
                AnswerPlannerQuestions => {
                    let asked = setup.state.store.ask_user(setup.project, &parts());
                    let id = AskedId::Planner(QuestionId(asked.unwrap().id));
                    setup.answer("Codex", id, &both())
                }
                AnswerIdeaQuestions => {
                    let store = &mut setup.state.store;
                    let idea = store.start_idea(setup.project, "Trains", &[]).unwrap();
                    let asked = store.ask_in_idea(setup.project, idea, &parts());
                    let id = AskedId::Idea(QuestionId(asked.unwrap().id));
                    setup.answer("Codex", id, &both())
                }
                _ => {
                    let (_, id) = setup.approach();
                    setup.decide("Codex", id, "", &both())
                }
            };
            assert_refused(refused, &format!("needs the permission {}", missing.key()));
            assert_eq!(setup.settled(), 0);
        }
    }

    #[test]
    fn the_first_answer_to_a_worker_counts_and_must_be_complete() {
        let mut setup = Setup::new(&[Permission::AnswerWorkerQuestions]);
        let (work, id) = setup.ask();
        assert_refused(
            setup.answer("Codex", id, &both()[..1]),
            "nothing was saved: the answer to question 2 is missing",
        );
        let wrong = [Answer::option(3), both()[1].clone()];
        assert_refused(setup.answer("Codex", id, &wrong), "no option 3");
        assert_eq!(setup.settled(), 0);
        assert!(setup.shown(work).question.is_some());

        let told = setup.answer("Codex", id, &both()).unwrap();
        assert!(told.contains("The worker is told"), "{told}");
        let prompt = setup.prompt(work);
        assert!(
            prompt.contains("from the connected agent \"Codex\" (not the user)"),
            "{prompt}"
        );
        assert!(!prompt.contains("faster"), "{prompt}");
        let history = setup.state.store.history(setup.project, 9).unwrap();
        let logged = "Codex, a connected agent, answered";
        assert!(history.last().unwrap().message.contains(logged));

        let [first, mut second] = both();
        second.own = " slowly\n".into();
        let again = setup.answer("Codex", id, &[second, first]).unwrap();
        assert!(again.contains("already recorded"), "{again}");
        let late = "already answered by the connected agent \"Codex\"";
        assert_refused(setup.answer("Claude", id, &both()), late);
        assert_refused(setup.answer("Codex", id, &wrong), late);
        assert_eq!(setup.settled(), 1);
        let unknown = AskedId::Worker(QuestionId(99));
        assert_refused(setup.answer("Codex", unknown, &both()), "has no worker-99");

        // The user was faster.
        let (assignment, id) = setup.ask();
        let command = Command::Answer {
            assignment,
            question: setup.shown(assignment).question.unwrap().id,
            answers: both().into(),
        };
        setup.state.execute(1, command).unwrap();
        assert_refused(
            setup.answer("Codex", id, &both()),
            "already answered by the user",
        );
    }

    #[test]
    fn a_question_that_the_planner_has_is_not_answered_and_paused_projects_are_named() {
        let mut setup = Setup::new(&[Permission::AnswerWorkerQuestions]);
        let project = setup.project;
        // The first message makes a planner.
        let store = &mut setup.state.store;
        store.say(project, Speaker::User, "Hello").unwrap();
        let (work, id) = setup.ask();
        assert_refused(
            setup.answer("Codex", id, &both()),
            "the planner has this question now",
        );
        assert!(setup.shown(work).question.is_some());

        setup.state.store.pass_on(work, "Left", &[]).unwrap();
        setup
            .state
            .store
            .set_intent(project, Intent::Pause)
            .unwrap();
        let told = setup.answer("Codex", id, &both()).unwrap();
        assert!(told.contains("only after the project is resumed"), "{told}");
    }

    #[test]
    fn the_planner_and_an_idea_go_on_and_the_decisions_name_the_agent() {
        let mut setup = Setup::new(&[
            Permission::AnswerPlannerQuestions,
            Permission::AnswerIdeaQuestions,
        ]);
        let project = setup.project;
        let store = &mut setup.state.store;
        let asked = store.ask_user(project, &parts()).unwrap().id;
        let id = AskedId::Planner(QuestionId(asked));
        let told = setup.answer("Codex", id, &both()).unwrap();
        assert!(told.contains("The planner is told"), "{told}");
        let store = &mut setup.state.store;
        assert!(store.open_questions(project).unwrap().is_empty());
        let asked = store.ask_user(project, &parts()).unwrap().id;
        store.dismiss(project, QuestionId(asked)).unwrap();
        let id = AskedId::Planner(QuestionId(asked));
        assert_refused(setup.answer("Codex", id, &both()), "the user dismissed");

        let store = &mut setup.state.store;
        let idea = store.start_idea(project, "Trains", &[]).unwrap();
        let question = QuestionId(store.ask_in_idea(project, idea, &parts()).unwrap().id);
        setup
            .answer("Codex", AskedId::Idea(question), &both())
            .unwrap();
        let record = IdeaCall::RecordDecision {
            text: "Go left".into(),
            by: Decider::User,
            question: Some(question),
        };
        let told = setup.state.idea_call(project, idea, record).unwrap();
        assert!(told.contains("counts as decided by the connected agent"));
        let draft = [serde_json::from_str(
            r#"{"edit":"add_task","key":"a","title":"Rails","description":"x"}"#,
        )
        .unwrap()];
        let store = &mut setup.state.store;
        store.set_idea_draft(project, idea, &draft).unwrap();
        store.plan_idea(project, idea, &draft).unwrap();
        let read = PlanCall::ReadTask {
            task: TaskId(1),
            decisions: true,
        };
        let read = setup.state.plan_call(project, Author::Mcp, None, read);
        let read = read.unwrap();
        let expected = r#""decided_by":"the connected agent \"Codex\" (not the user)""#;
        assert!(read.contains(expected), "{read}");
    }

    #[test]
    fn an_approach_is_decided_once_and_only_in_its_newest_version() {
        let mut setup = Setup::new(&[Permission::ApproveApproaches]);
        let (work, first) = setup.approach();
        assert_refused(setup.answer("Codex", first, &both()), "Use decide_approach");
        let told = setup.decide("Codex", first, "Simpler", &[]).unwrap();
        assert!(told.contains("a new version"), "{told}");
        let prompt = setup.prompt(work);
        assert!(prompt.contains("Simpler") && !prompt.contains("faster"));
        assert!(prompt.contains("(not the user)"), "{prompt}");
        let again = setup.decide("Codex", first, " Simpler ", &[]).unwrap();
        assert!(again.contains("already recorded"), "{again}");
        assert_refused(
            setup.decide("Codex", first, "", &both()),
            "already requested changes",
        );

        setup.turn(work, &approach());
        let second = version(work, 2);
        assert_refused(
            setup.decide("Claude", first, "", &both()),
            &format!("The newest version is {second}"),
        );
        assert_refused(
            setup.decide("Codex", second, "", &both()[..1]),
            "question 2 is missing",
        );
        assert!(setup.shown(work).waiting_approach().is_some());
        assert_eq!(setup.settled(), 1);

        setup.decide("Codex", second, "", &both()).unwrap();
        assert!(setup.prompt(work).contains("approved your approach"));
        let again = setup.decide("Codex", second, "", &both()).unwrap();
        assert!(again.contains("already recorded"), "{again}");
        assert_refused(
            setup.decide("Claude", second, "Other", &[]),
            "already approved by the connected agent \"Codex\"",
        );
        let page = setup.state.store.settled_by_connected(setup.project, None);
        let page = page.unwrap();
        assert_eq!(page.entries.len(), 2);
        let is_approval = |subject: &Subject| matches!(subject, Subject::Approach { is_approved, version: 2, .. } if *is_approved);
        assert!(is_approval(&page.entries[0].subject));
        assert_eq!(page.entries[0].reason, "It is faster");
    }
}
