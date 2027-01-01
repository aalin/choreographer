//! What the runs of agents cost, and which models and how many tokens they used.

use super::{RunId, Store, plan::from_json};
use crate::Result;
use crate::tokens::{Counted, PerModel};
use choreographer_core::assignment::{AssignmentId, Member};
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectId;
use choreographer_core::usage::{
    ContextOf, Cost, ModelTokens, ProjectUsage, Purpose, RunKind, RunTokens, RunUsage, Spending,
    TokenRun, Tokens, WorkReason,
};
use rusqlite::{OptionalExtension, Row, params};
use std::collections::{HashMap, HashSet};

/// More runs are not sent to clients. A run takes about 400 bytes, so all of them are below the
/// 4 MB that the output of a run can have, too.
const MAX_RUNS: usize = 10_000;

/// A run, and its assignment unless it is a turn of the planner.
type OwnedRun = (RunId, Option<AssignmentId>, RunUsage);

/// A session of an agent, which can go over several runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// What its first run for the wanted tasks was for, and when that began.
    pub purpose: Purpose,
    pub started_at: i64,
    /// The last one that is known.
    pub model: Option<String>,
    pub is_running: bool,
    /// Oldest first.
    pub runs: Vec<RunId>,
}

/// What the agent of a run reported, as it is stored.
#[derive(Default)]
struct Reported {
    session: PerModel,
    before: PerModel,
    after: PerModel,
}

/// What is known about a session after some of its runs.
#[derive(Default)]
struct SessionSoFar {
    /// The last sum that the agent reported.
    total: PerModel,
    /// The steps since then, which the next sum can include.
    cut_off: PerModel,
}

impl SessionSoFar {
    /// Finds the tokens of the next run alone.
    fn next(&mut self, run: Reported) -> RunTokens {
        let is_incomplete = !run.after.is_empty();
        if run.session.is_empty() && !is_incomplete {
            return RunTokens::Unknown;
        }
        let mut own = PerModel::default();
        if !run.session.is_empty() {
            // A smaller sum means that the agent started to count from zero.
            own = match run.session.continues(&self.total) {
                true => run.session.without(&self.total),
                false => run.session.clone(),
            };
            // An agent that was killed may have lost what it used. The sum includes it if the
            // steps of this run leave about that much unexplained. Only the input can tell,
            // because the output of steps is not final.
            let unexplained = own.all_input().saturating_sub(run.before.all_input());
            if unexplained >= self.cut_off.all_input().div_ceil(2) {
                own = own.without(&self.cut_off);
            }
            self.cut_off = PerModel::default();
            self.total = run.session;
        }
        own.add_all(&run.after);
        self.cut_off.add_all(&run.after);
        let models = own.0.into_iter().map(|(model, tokens)| ModelTokens {
            model: Some(model).filter(|model| !model.is_empty()),
            tokens,
        });
        RunTokens::Known {
            models: models.collect(),
            is_incomplete,
        }
    }
}

/// Takes the place of the kind for runs of the architect, which have none.
const ARCHITECT: &str = "architect";

/// What a run was for. Its row begins with the ID, the kind or [`ARCHITECT`], and whether it is a handover and one of
/// the planner.
fn purpose(row: &Row<'_>) -> Result<Purpose> {
    let kind: Option<String> = row.get(1)?;
    if kind.as_deref() == Some(ARCHITECT) {
        return Ok(Purpose::Architect);
    }
    let kind = kind.as_deref().and_then(RunKind::parse);
    Ok(match (row.get(2)?, row.get(3)?) {
        (true, _) => Purpose::Handover,
        (false, true) => Purpose::Planning,
        (false, false) => kind.unwrap_or(RunKind::Work).into(),
    })
}

/// All tasks of an assignment.
pub(super) fn tasks(task: Option<i64>, members: Option<String>) -> Result<Vec<TaskId>> {
    let members: Vec<Member> = members.map_or(Ok(Vec::new()), |json| from_json(&json))?;
    let members = members.into_iter().map(|member| member.task);
    Ok(task.map(TaskId).into_iter().chain(members).collect())
}

impl Store {
    /// Records that the agent of a run has started, or that it had none after all. The cost
    /// that it reports covers all runs of the session so far.
    pub fn set_run_session(&mut self, run: RunId, session: Option<&str>) -> Result<()> {
        let sql = "UPDATE runs SET session = ?2 WHERE id = ?1";
        self.db.execute(sql, params![run.0, session])?;
        Ok(())
    }

    /// Records what the agent of a run is started with, see `reuse::settings`.
    pub fn set_run_settings(&mut self, run: RunId, settings: &str) -> Result<()> {
        let sql = "UPDATE runs SET settings = ?2 WHERE id = ?1";
        self.db.execute(sql, params![run.0, settings])?;
        Ok(())
    }

    /// The tasks that an assignment was made for, also if they belong to other work now.
    pub fn tasks_for(&self, id: AssignmentId) -> Result<Vec<TaskId>> {
        let sql = "SELECT for_task, members FROM assignments WHERE id = ?1";
        let found = self
            .db
            .query_row(sql, [id.0], |row| Ok((row.get(0)?, row.get(1)?)));
        let (task, members) = found?;
        tasks(task, members)
    }

    /// Records the model that the agent of a run uses now. Returns whether that is new.
    pub fn set_run_model(&mut self, run: RunId, model: &str) -> Result<bool> {
        let sql = "UPDATE runs SET model = ?2 WHERE id = ?1 AND model IS NOT ?2";
        Ok(self.db.execute(sql, params![run.0, model])? > 0)
    }

    /// The model of the planner's newest run, if it is known.
    pub fn planner_model(&self, project: ProjectId) -> Result<Option<String>> {
        let sql =
            "SELECT model FROM runs WHERE planner_of = ?1 AND idea_id IS NULL AND NOT is_architect
                   ORDER BY id DESC LIMIT 1";
        let model = self.db.query_row(sql, [project.0], |row| row.get(0));
        Ok(model.optional()?.flatten())
    }

    /// Keeps what the output of a run says about its tokens.
    pub fn set_tokens(&mut self, run: RunId, counted: &Counted) -> Result<()> {
        // SQLite has no larger numbers.
        let number = |count: u64| i64::try_from(count).unwrap_or(i64::MAX);
        let transaction = self.db.transaction()?;
        transaction.execute("DELETE FROM tokens WHERE run_id = ?1", [run.0])?;
        let after = counted.after();
        let parts = [
            ("session", &counted.session),
            ("before", &counted.before),
            ("after", &after),
        ];
        for (part, models) in parts {
            for (model, tokens) in &models.0 {
                transaction.execute(
                    "INSERT INTO tokens (run_id, part, model, input, cache_write, cache_read,
                         output) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        run.0,
                        part,
                        model,
                        number(tokens.input),
                        number(tokens.cache_write),
                        number(tokens.cache_read),
                        number(tokens.output),
                    ],
                )?;
            }
        }
        transaction.execute(
            "UPDATE runs SET largest_context = ?2, steps = ?3, has_counted = 1, has_steps = 1
             WHERE id = ?1",
            params![
                run.0,
                counted.largest_context.map(number),
                counted.steps().map(number),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Records the steps of a run whose tokens are already stored.
    pub fn set_steps(&mut self, run: RunId, steps: Option<u64>) -> Result<()> {
        let steps = steps.map(|steps| i64::try_from(steps).unwrap_or(i64::MAX));
        let sql = "UPDATE runs SET steps = ?2, has_steps = 1 WHERE id = ?1";
        self.db.execute(sql, params![run.0, steps])?;
        Ok(())
    }

    /// Makes all runs like those from before steps were counted, and changes the output of one.
    #[cfg(test)]
    pub fn before_steps(&mut self, run: RunId, output: i64) {
        let sql = "UPDATE runs SET steps = NULL, has_steps = 0";
        self.db.execute(sql, []).unwrap();
        let sql = "UPDATE tokens SET output = ?2 WHERE run_id = ?1";
        self.db.execute(sql, params![run.0, output]).unwrap();
    }

    /// Ended runs of agents whose output was not searched for tokens or steps yet, oldest first,
    /// and whether their tokens are stored.
    pub fn uncounted_runs(&self) -> Result<Vec<(RunId, bool)>> {
        let sql = "SELECT id, has_counted FROM runs WHERE has_steps = 0 AND ended_at IS NOT NULL
                   AND session IS NOT NULL ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let runs = query.query_map([], |row| Ok((RunId(row.get(0)?), row.get(1)?)))?;
        Ok(runs.collect::<rusqlite::Result<_>>()?)
    }

    /// All runs of a project with their own tokens and costs, oldest first. While earlier runs are filled
    /// in, a later run of the same session can have too many.
    pub fn token_runs(&self, project: ProjectId) -> Result<Vec<TokenRun>> {
        let mut reported = self.reported_tokens(project)?;
        let costs = self.project_runs(project)?.into_iter();
        let costs: HashMap<_, _> = costs.map(|(id, _, run)| (id, run.cost)).collect();
        let mut query = self.db.prepare(
            "SELECT r.id, iif(r.is_architect, 'architect', r.kind), r.is_handover,
                 r.planner_of IS NOT NULL, r.session, a.for_task,
                 r.started_at, r.ended_at, r.model, r.largest_context, a.members,
                 r.steps, r.reason
             FROM runs r LEFT JOIN assignments a ON a.id = r.assignment_id
             WHERE a.project_id = ?1 OR r.planner_of = ?1 ORDER BY r.id",
        )?;
        let mut rows = query.query([project.0])?;
        let mut sessions: HashMap<String, SessionSoFar> = HashMap::new();
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            let id = RunId(row.get(0)?);
            let purpose = purpose(row)?;
            let ended_at: Option<i64> = row.get(7)?;
            let session: Option<String> = row.get(4)?;
            let tokens = match session {
                _ if ended_at.is_none() => RunTokens::Running,
                None => RunTokens::NoAgent,
                Some(session) => {
                    let reported = reported.remove(&id.0).unwrap_or_default();
                    sessions.entry(session).or_default().next(reported)
                }
            };
            let context: Option<i64> = row.get(9)?;
            let steps: Option<i64> = row.get(11)?;
            let tasks = tasks(row.get(5)?, row.get(10)?)?;
            let reason: Option<String> = row.get(12)?;
            runs.push(TokenRun {
                purpose,
                reason: reason.as_deref().and_then(WorkReason::parse),
                tasks,
                started_at: row.get(6)?,
                ended_at,
                model: row.get(8)?,
                tokens,
                cost: costs.get(&id).copied().unwrap_or_default(),
                largest_context: context.map(|size| size as u64),
                steps: steps.map(|steps| steps as u64),
            });
        }
        Ok(runs)
    }

    /// The sessions of the planner, or those for exactly these tasks, but not those of ideas and of
    /// the architect. The oldest comes first. A
    /// session that went on from other work has the runs of that, too, because they are part of its
    /// context, but not those of later work.
    pub fn sessions(&self, project: ProjectId, of: &ContextOf) -> Result<Vec<Session>> {
        let mut query = self.db.prepare(
            "SELECT r.id, r.kind, r.is_handover, r.planner_of IS NOT NULL, r.session, r.started_at,
                 r.ended_at IS NULL, r.model, a.for_task, a.members
             FROM runs r LEFT JOIN assignments a ON a.id = r.assignment_id
             WHERE (a.project_id = ?1 OR r.planner_of = ?1) AND r.session IS NOT NULL
                 AND r.idea_id IS NULL AND NOT r.is_architect
             ORDER BY r.id",
        )?;
        let mut rows = query.query([project.0])?;
        let mut indexes: HashMap<String, usize> = HashMap::new();
        let mut sessions: Vec<Session> = Vec::new();
        // Runs of other work that a wanted run of the same session may follow.
        let mut others: HashMap<String, Vec<RunId>> = HashMap::new();
        while let Some(row) = rows.next()? {
            let is_planner: bool = row.get(3)?;
            let is_wanted = match of {
                ContextOf::Planner => is_planner,
                ContextOf::Tasks(wanted) => {
                    let tasks: HashSet<_> = tasks(row.get(8)?, row.get(9)?)?.into_iter().collect();
                    !is_planner && !tasks.is_empty() && tasks == wanted.iter().copied().collect()
                }
            };
            let (id, name): (_, String) = (RunId(row.get(0)?), row.get(4)?);
            if !is_wanted {
                others.entry(name).or_default().push(id);
                continue;
            }
            let earlier = others.remove(&name).unwrap_or_default();
            let index = *indexes.entry(name).or_insert(sessions.len());
            if index == sessions.len() {
                sessions.push(Session {
                    purpose: purpose(row)?,
                    started_at: row.get(5)?,
                    model: None,
                    is_running: false,
                    runs: Vec::new(),
                });
            }
            let session = &mut sessions[index];
            session.runs.extend(earlier);
            session.runs.push(id);
            session.is_running |= row.get::<_, bool>(6)?;
            session.model = row.get::<_, Option<String>>(7)?.or(session.model.take());
        }
        Ok(sessions)
    }

    /// The newest runs of a project with their tokens, and the titles of their tasks.
    pub fn spending(&self, project: ProjectId) -> Result<Spending> {
        let mut runs = self.token_runs(project)?;
        let left_out = runs.len().saturating_sub(MAX_RUNS);
        runs.drain(..left_out);
        let used: HashSet<_> = runs.iter().flat_map(|run| &run.tasks).collect();
        let sql = "SELECT id, title FROM tasks WHERE project_id = ?1 ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let titles = query.query_map([project.0], |row| Ok((TaskId(row.get(0)?), row.get(1)?)))?;
        let mut titles = titles.collect::<rusqlite::Result<Vec<_>>>()?;
        titles.retain(|(task, _)| used.contains(task));
        Ok(Spending {
            runs,
            titles,
            left_out,
        })
    }

    /// What the agents of a project reported, by the ID of the run.
    fn reported_tokens(&self, project: ProjectId) -> Result<HashMap<i64, Reported>> {
        let mut query = self.db.prepare(
            "SELECT t.run_id, t.part, t.model, t.input, t.cache_write, t.cache_read, t.output
             FROM runs r LEFT JOIN assignments a ON a.id = r.assignment_id
             JOIN tokens t ON t.run_id = r.id
             WHERE a.project_id = ?1 OR r.planner_of = ?1",
        )?;
        let mut rows = query.query([project.0])?;
        let mut reported: HashMap<i64, Reported> = HashMap::new();
        while let Some(row) = rows.next()? {
            let number = |column| row.get::<_, i64>(column).map(|count| count as u64);
            let tokens = Tokens {
                input: number(3)?,
                cache_write: number(4)?,
                cache_read: number(5)?,
                output: number(6)?,
            };
            let run = reported.entry(row.get(0)?).or_default();
            let part: String = row.get(1)?;
            let part = match part.as_str() {
                "session" => &mut run.session,
                "before" => &mut run.before,
                _ => &mut run.after,
            };
            part.add(&row.get::<_, String>(2)?, tokens);
        }
        Ok(reported)
    }

    /// The sum of everything that ever ran in a project.
    pub fn project_usage(&self, project: ProjectId) -> Result<ProjectUsage> {
        let mut usage = ProjectUsage::default();
        let sql = "SELECT id FROM runs WHERE planner_of = ?1 AND is_architect";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| Ok(RunId(row.get(0)?)))?;
        let of_architect = rows.collect::<rusqlite::Result<HashSet<_>>>()?;
        for (id, assignment, run) in self.project_runs(project)? {
            usage.total.add(run.cost);
            if of_architect.contains(&id) {
                usage.architect.add(run.cost);
            } else if assignment.is_none() {
                usage.planner.add(run.cost);
            }
        }
        Ok(usage)
    }

    /// The runs of each assignment, oldest first.
    pub(super) fn runs_by_assignment(
        &self,
        project: ProjectId,
    ) -> Result<HashMap<AssignmentId, Vec<RunUsage>>> {
        let mut runs: HashMap<_, Vec<_>> = HashMap::new();
        for (_, assignment, run) in self.project_runs(project)? {
            if let Some(assignment) = assignment {
                runs.entry(assignment).or_default().push(run);
            }
        }
        Ok(runs)
    }

    pub(super) fn runs_of(&self, id: AssignmentId) -> Result<Vec<RunUsage>> {
        // The session can have begun with other work, whose cost is part of what it reports.
        let condition = "r.assignment_id = ?1
             OR r.session IN (SELECT session FROM runs WHERE assignment_id = ?1)";
        let runs = self.costs(condition, id.0)?.into_iter();
        let own = runs.filter(|(_, assignment, _)| *assignment == Some(id));
        Ok(own.map(|(_, _, run)| run).collect())
    }

    fn project_runs(&self, project: ProjectId) -> Result<Vec<OwnedRun>> {
        self.costs("a.project_id = ?1 OR r.planner_of = ?1", project.0)
    }

    /// Reads runs with their own cost, oldest first. `condition` must select whole sessions.
    fn costs(&self, condition: &str, id: i64) -> Result<Vec<OwnedRun>> {
        let sql = format!(
            "SELECT r.assignment_id, r.kind, r.session, r.cost_usd, r.ended_at IS NOT NULL,
                 r.model, r.id, r.started_at, r.ended_at
             FROM runs r LEFT JOIN assignments a ON a.id = r.assignment_id
             WHERE {condition} ORDER BY r.id"
        );
        let mut query = self.db.prepare(&sql)?;
        let mut rows = query.query([id])?;
        let mut sessions = HashMap::new();
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            let kind: Option<String> = row.get(1)?;
            let session: Option<String> = row.get(2)?;
            // An agent that crashes can report zero, which only means that it does not know.
            let reported = row.get::<_, Option<f64>>(3)?.filter(|cost| *cost > 0.0);
            let has_ended: bool = row.get(4)?;
            let cost = match (session, reported) {
                _ if !has_ended => Cost::Running,
                (None, _) => Cost::NoAgent,
                (Some(_), None) => Cost::Unknown,
                (Some(session), Some(reported)) => {
                    let total = (reported * 1e6).round() as u64;
                    let before = sessions.insert(session, total).unwrap_or(0);
                    // A smaller total means that the agent started to count from zero.
                    let micro_usd = total.checked_sub(before).unwrap_or(total);
                    Cost::Reported { micro_usd }
                }
            };
            let kind = kind.as_deref().and_then(RunKind::parse);
            let kind = kind.unwrap_or(RunKind::Work);
            let assignment = row.get::<_, Option<i64>>(0)?.map(AssignmentId);
            let id = RunId(row.get(6)?);
            let run = RunUsage {
                kind,
                cost,
                model: row.get(5)?,
                started_at: row.get(7)?,
                ended_at: row.get(8)?,
            };
            runs.push((id, assignment, run));
        }
        Ok(runs)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Change, MIGRATIONS, Owner, migrate};
    use super::*;
    use crate::config::Provider;
    use choreographer_core::assignment::RunEnd;
    use choreographer_core::graph::Author;
    use choreographer_core::protocol::Speaker;
    use choreographer_core::usage::Usage;
    use rusqlite::Connection;
    use std::path::Path;

    struct Runs {
        _temp: tempfile::TempDir,
        store: Store,
        project: ProjectId,
    }

    impl Runs {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(&temp.path().join("test.db")).unwrap();
            let project = store.project_at(Path::new("/project")).unwrap().id;
            store.say(project, Speaker::User, "Hello").unwrap();
            Self {
                _temp: temp,
                store,
                project,
            }
        }

        fn add(&mut self) -> AssignmentId {
            self.store
                .add_task(self.project, "Task", "", Default::default())
                .unwrap()
        }

        fn run(
            &mut self,
            id: AssignmentId,
            kind: RunKind,
            session: Option<&str>,
            cost: Option<f64>,
        ) {
            let run = self.store.start_run(id, kind).unwrap();
            self.store.set_run_session(run, session).unwrap();
            let end = RunEnd::Interrupted;
            self.store.end_run(run, &end, None, cost).unwrap();
        }

        fn plan(&mut self, session: &str, cost: Option<f64>) {
            let run = self.store.start_planner_run(self.project, &[]).unwrap();
            self.store.set_run_session(run, Some(session)).unwrap();
            self.store
                .end_planner_run(run, self.project, &RunEnd::Incomplete, None, cost)
                .unwrap();
        }

        /// The sum of an assignment, and its runs.
        fn of(&self, id: AssignmentId) -> (String, Vec<String>) {
            let shown = self.store.assignment(id).unwrap().shown;
            let all = self.store.assignments(self.project).unwrap().into_iter();
            let listed = all.map(|a| a.shown).find(|a| a.id == id);
            assert!(listed.is_none_or(|listed| listed == shown));
            let runs = shown.runs.iter().map(ToString::to_string);
            (shown.usage.to_string(), runs.collect())
        }

        fn project(&self) -> (String, String) {
            let usage = self.store.project_usage(self.project).unwrap();
            (usage.total.to_string(), usage.planner.to_string())
        }
    }

    #[test]
    fn the_most_runs_fit_into_a_message() {
        let model = ModelTokens {
            model: Some("claude-sonnet-5-6".into()),
            tokens: Tokens {
                input: 10_000,
                cache_write: 1_000_000,
                cache_read: 100_000_000,
                output: 100_000,
            },
        };
        let run = TokenRun {
            purpose: Purpose::Work,
            reason: Some(WorkReason::RequestedChanges),
            tasks: vec![TaskId(1000)],
            started_at: 1_800_000_000_000,
            ended_at: Some(1_800_000_000_000),
            model: Some("claude-sonnet-5-6".into()),
            tokens: RunTokens::Known {
                models: vec![model],
                is_incomplete: false,
            },
            cost: Cost::Reported {
                micro_usd: 100_000_000,
            },
            largest_context: Some(200_000),
            steps: Some(100),
        };
        let size = serde_json::to_string(&run).unwrap().len();
        assert!(size * MAX_RUNS < 4_000_000, "{size}");
    }

    #[test]
    fn a_session_reports_its_whole_cost_each_time() {
        let mut runs = Runs::new();
        let id = runs.add();
        runs.run(id, RunKind::Work, Some("worker"), Some(1.0));
        runs.run(id, RunKind::Review, Some("reviewer"), Some(0.2));
        runs.run(id, RunKind::Work, Some("worker"), Some(1.5));
        runs.run(id, RunKind::Merge, None, None);
        let (sum, single) = runs.of(id);
        assert_eq!(sum, "$1.70");
        assert_eq!(
            single,
            ["work $1.00", "review $0.20", "work $0.50", "merge"]
        );
    }

    #[test]
    fn runs_with_tokens_have_their_own_cost() {
        let mut runs = Runs::new();
        let id = runs.add();
        runs.run(id, RunKind::Work, Some("worker"), Some(1.0));
        runs.plan("planner", Some(0.1));
        runs.run(id, RunKind::Work, Some("worker"), None);
        runs.plan("planner", Some(0.3));
        runs.run(id, RunKind::Work, Some("worker"), Some(1.5));
        runs.run(id, RunKind::Merge, None, None);
        runs.store.start_run(id, RunKind::Work).unwrap();
        let found = runs.store.token_runs(runs.project).unwrap().into_iter();
        let found: Vec<_> = found.map(|run| (run.purpose, run.cost)).collect();
        let reported = |micro_usd| Cost::Reported { micro_usd };
        let expected = [
            (Purpose::Work, reported(1_000_000)),
            (Purpose::Planning, reported(100_000)),
            (Purpose::Work, Cost::Unknown),
            (Purpose::Planning, reported(200_000)),
            (Purpose::Work, reported(500_000)),
            (Purpose::Merge, Cost::NoAgent),
            (Purpose::Work, Cost::Running),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_session_that_counts_from_zero_again_is_added() {
        let mut runs = Runs::new();
        let id = runs.add();
        for cost in [1.0, 0.25, 0.75] {
            runs.run(id, RunKind::Work, Some("a"), Some(cost));
        }
        let (sum, single) = runs.of(id);
        assert_eq!(sum, "$1.75");
        assert_eq!(single, ["work $1.00", "work $0.25", "work $0.50"]);
    }

    #[test]
    fn a_missing_cost_makes_the_sum_a_minimum() {
        let mut runs = Runs::new();
        let id = runs.add();
        runs.run(id, RunKind::Work, Some("a"), None);
        assert_eq!(runs.of(id).0, "unknown");
        runs.run(id, RunKind::Work, Some("a"), Some(0.0));
        runs.run(id, RunKind::Work, Some("a"), Some(1.2));
        let (sum, single) = runs.of(id);
        assert_eq!(sum, "$1.20+");
        assert_eq!(single, ["work unknown", "work unknown", "work $1.20"]);
        assert_eq!(runs.project(), ("$1.20+".into(), "$0.00".into()));
    }

    #[test]
    fn a_run_without_an_agent_or_an_end_is_not_missing() {
        let mut runs = Runs::new();
        let id = runs.add();
        // Its setup failed.
        runs.run(id, RunKind::Work, None, None);
        let run = runs.store.start_run(id, RunKind::Work).unwrap();
        runs.store.set_run_session(run, Some("a")).unwrap();
        let (sum, single) = runs.of(id);
        assert_eq!(sum, "$0.00");
        assert_eq!(single, ["work", "work running"]);
        assert!(runs.store.assignment(id).unwrap().shown.usage.is_empty());
    }

    #[test]
    fn a_run_keeps_its_last_model() {
        let mut runs = Runs::new();
        let id = runs.add();
        runs.run(id, RunKind::Work, Some("a"), None);
        let run = runs.store.start_run(id, RunKind::Work).unwrap();
        for (model, is_new) in [("one", true), ("one", false), ("two", true)] {
            assert_eq!(runs.store.set_run_model(run, model).unwrap(), is_new);
        }
        let end = RunEnd::Interrupted;
        runs.store.end_run(run, &end, None, None).unwrap();
        let shown = runs.store.assignment(id).unwrap().shown;
        let models: Vec<_> = shown.runs.iter().map(|run| run.model.as_deref()).collect();
        assert_eq!(models, [None, Some("two")]);
    }

    #[test]
    fn the_model_of_the_planner_is_that_of_its_newest_run() {
        let mut runs = Runs::new();
        let model = |runs: &Runs| runs.store.planner_model(runs.project).unwrap();
        assert_eq!(model(&runs), None);
        let run = runs.store.start_planner_run(runs.project, &[]).unwrap();
        assert!(runs.store.set_run_model(run, "one").unwrap());
        assert_eq!(model(&runs).as_deref(), Some("one"));
        runs.plan("planner", None);
        assert_eq!(model(&runs), None);
        let other = runs.store.project_at(Path::new("/other")).unwrap().id;
        assert_eq!(runs.store.planner_model(other).unwrap(), None);
    }

    #[test]
    fn a_project_includes_its_planner_and_cancelled_work_but_no_other_project() {
        let mut runs = Runs::new();
        let first = runs.add();
        runs.run(first, RunKind::Work, Some("a"), Some(1.0));
        runs.store.cancel(first).unwrap();
        // The task now belongs to other work.
        let task = runs.store.assignment(first).unwrap().tasks[0].id;
        let second = runs
            .store
            .assign(runs.project, task, Default::default(), None)
            .unwrap();
        runs.run(second, RunKind::Work, Some("b"), Some(0.5));
        runs.plan("planner", Some(0.1));
        runs.plan("planner", Some(0.3));
        assert_eq!(runs.project(), ("$1.80".into(), "$0.30".into()));

        // The session is handed over, and the new one counts from zero.
        let (project, store) = (runs.project, &mut runs.store);
        let run = store.start_handover(project).unwrap();
        store.set_run_session(run, Some("planner")).unwrap();
        let (end, text) = (RunEnd::Incomplete, Some("Notes"));
        let ended = store.end_handover(run, project, &end, text, Some(0.35));
        ended.unwrap();
        runs.plan("planner 2", Some(0.05));
        runs.plan("planner 2", Some(0.45));
        assert_eq!(runs.project(), ("$2.30".into(), "$0.80".into()));

        let other = runs.store.project_at(Path::new("/other")).unwrap().id;
        assert!(runs.store.project_usage(other).unwrap().total.is_empty());
    }

    #[test]
    fn runs_from_before_sessions_were_recorded_are_added_correctly() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..4]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO planners (project_id, session) VALUES (1, 'planner');
             INSERT INTO assignments (id, project_id, prompt, session, created_at)
                 VALUES (1, 1, '', 'worker', 0);
             INSERT INTO runs (assignment_id, planner_of, started_at, ended_at, ending, cost_usd)
             VALUES
                 (NULL, 1, 0, 1, 'Incomplete', 0.5),
                 (1, NULL, 0, 1, 'Asked', 1.0),
                 (1, NULL, 0, 1, 'ForReview { by_agent: true }', 1.5),
                 (1, NULL, 0, 1, 'ChangesRequested(\"x\")', 0.2),
                 (1, NULL, 0, 1, 'ForReview { by_agent: true }', 1.75),
                 (1, NULL, 0, 1, 'Crashed', NULL),
                 (1, NULL, 0, 1, 'Accepted', 0.3),
                 (1, NULL, 0, 1, 'Interrupted', NULL),
                 (1, NULL, 0, 1, 'Merged', NULL),
                 (NULL, 1, 0, 1, 'Incomplete', 0.75);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let store = Store::with(db);
        let runs = store.runs_of(AssignmentId(1)).unwrap();
        assert!(runs.iter().all(|run| run.model.is_none()));
        assert_eq!(store.planner_model(ProjectId(1)).unwrap(), None);
        let runs: Vec<_> = runs.iter().map(ToString::to_string).collect();
        assert_eq!(
            runs,
            [
                "work $1.00",
                "work $0.50",
                "review $0.20",
                "work $0.25",
                "review unknown",
                "review $0.30",
                "merge",
                "merge",
            ]
        );
        let usage = store.project_usage(ProjectId(1)).unwrap();
        let planner = Usage {
            micro_usd: 750_000,
            is_minimum: false,
        };
        assert_eq!(usage.planner, planner);
        assert_eq!(usage.total.to_string(), "$3.00+");
    }

    #[test]
    fn a_session_moves_once_and_both_tasks_keep_their_own_numbers() {
        let mut runs = Runs::new();
        let (project, store) = (runs.project, &mut runs.store);
        // All change the same code.
        let tasks = [1, 2, 3].map(|number| {
            serde_json::json!({
                "edit": "add_task", "key": number.to_string(), "title": "Task", "description": "x",
            })
        });
        let specify = [1, 2, 3].map(|number| {
            serde_json::json!({
                "edit": "set_specification", "task": number, "specification": "x", "paths": ["src"],
            })
        });
        for (base, edits) in [(0, tasks), (1, specify)] {
            let edits = serde_json::from_value(serde_json::json!(edits)).unwrap();
            let change = Change {
                project,
                base,
                edits: &edits as &Vec<_>,
                reason: "",
                author: Author::User,
                run: None,
                causes: &[],
            };
            store.change(&change).unwrap();
        }
        let assign = |store: &mut Store, task| {
            let settings = Some("same");
            let id = store.assign(project, TaskId(task), Default::default(), settings);
            store.assignment(id.unwrap()).unwrap()
        };
        // Each run reports the sums of the session, in tokens and in cents.
        let work = |store: &mut Store, id, sum: u64, end| {
            let run = store.start_run(id, RunKind::Work).unwrap();
            let owner = Owner::Assignment(id);
            store
                .set_session(owner, Provider::Claude, Some("s"))
                .unwrap();
            store.set_run_session(run, Some("s")).unwrap();
            store.set_run_settings(run, "same").unwrap();
            let mut counted = Counted::default();
            let tokens = Tokens {
                output: sum,
                ..Default::default()
            };
            counted.session.add("one", tokens);
            counted.largest_context = Some(sum);
            store.set_tokens(run, &counted).unwrap();
            let cost = Some(sum as f64 / 100.0);
            store.end_run(run, &end, None, cost).unwrap();
            run
        };
        let first = assign(store, 1).shown.id;
        let mut expected = vec![work(store, first, 100, RunEnd::Submitted)];
        assert_eq!(
            store.assignment(first).unwrap().shown.state.as_str(),
            "done"
        );

        let second = assign(store, 2);
        assert_eq!(second.session.as_deref(), Some("s"));
        assert_eq!(second.learned_from, Some(first));
        assert!(second.is_new_to_session);
        assert_eq!(store.assignment(first).unwrap().session, None);
        let third = assign(store, 3);
        assert_eq!((third.session, third.learned_from), (None, None));

        let second = second.shown.id;
        expected.push(work(store, second, 130, RunEnd::Crashed));
        assert!(store.assignment(second).unwrap().is_new_to_session);
        expected.push(work(store, second, 150, RunEnd::Incomplete));
        assert!(!store.assignment(second).unwrap().is_new_to_session);

        let used = |run: &TokenRun| match &run.tokens {
            RunTokens::Known { models, .. } => (run.tasks[0].0, models[0].tokens.output),
            other => panic!("{other:?}"),
        };
        let tokens = store.token_runs(project).unwrap();
        let tokens: Vec<_> = tokens.iter().map(used).collect();
        assert_eq!(tokens, [(1, 100), (2, 30), (2, 20)]);
        // The context of the second has everything from the first, but not the other way round.
        let context = |task| {
            let of = ContextOf::Tasks(vec![TaskId(task)]);
            let sessions = store.sessions(project, &of).unwrap();
            assert_eq!(sessions.len(), 1);
            sessions[0].runs.clone()
        };
        assert_eq!(context(1), expected[..1]);
        assert_eq!(context(2), expected);

        assert_eq!(runs.of(first).0, "$1.00");
        let own = vec!["work $0.30".to_owned(), "work $0.20".to_owned()];
        assert_eq!(runs.of(second), ("$0.50".into(), own));
        assert_eq!(runs.project().0, "$1.50");
    }
}
