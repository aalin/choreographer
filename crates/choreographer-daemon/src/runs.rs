//! Work on assignments: preparing a worktree, running the worker and saving the result.

use crate::adapted::{self, Judged};
use crate::agent::Role;
use crate::approach;
use crate::commits::{self, Messages};
use crate::config::Generated;
use crate::generated::{self, Rebuilt};
use crate::process;
use crate::promote;
use crate::repository;
use crate::reuse;
use crate::server::{Branches, Server, misfit_message};
use crate::steer;
use crate::store::{Answered, Compared, Owner, StoredAssignment, StoredProject, may_go_back};
use crate::supervise::{Changes, Context, ERRORS, GRACE, Stop, now, tail};
use crate::text::Collected;
use crate::turns;
use crate::worktree::{self, Combined, INTEGRATION, Merge, OutputLimit, Slot};
use crate::{Error, Result, text};
use choreographer_core::activity::{CallState, Entry, Output, What};
use choreographer_core::assignment::{
    AssignmentId, AssignmentState, Check, Fit, Found, Member, Misfit, Outcome, Review, RunEnd,
};
use choreographer_core::project::{ProjectId, ReadyForMain};
use choreographer_core::protocol::{Reply, WorkerCall};
use choreographer_core::settled::SettledBy;
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// How much of a check's output is kept.
pub(crate) const CHECK_LINES: usize = 60;

/// A longer diff needs a human, because an agent would have to read it all at once.
const MAX_DIFF: usize = 200_000;

/// How often an agent can send work back before the user has to look at it.
const MAX_ROUNDS: usize = 3;

/// How often the checks run when work is handed in, if other work is merged each time meanwhile.
/// After that, the work is compared again while it waits for its review.
const MAX_CHECKS: usize = 3;

/// The file of a run with the whole output of one of the checks.
pub(crate) fn check_log(index: usize) -> String {
    format!("check-{}.log", index + 1)
}

/// What came out of trying to merge finished work, before anything has moved.
enum Tried {
    /// It is part of the integration branch already.
    Merged,
    Fits {
        /// Where the integration branch was.
        integrated: String,
        /// Where it can move.
        merged: String,
    },
    Misfit(Misfit),
    Stopped,
}

/// Everything that the work needs, so that it does not have to ask the shared state.
pub struct Job {
    pub context: Context,
    pub assignment: StoredAssignment,
    /// What the agent is told about the images of the task, if there are any.
    pub images: Option<String>,
    /// What was decided about the ideas that the tasks come from.
    pub decisions: Option<String>,
    /// Why it leaves the old session behind and starts a new one, if it does.
    pub why_new: Option<&'static str>,
    pub max_build_output: OutputLimit,
    pub slot: PathBuf,
}

impl Job {
    fn id(&self) -> AssignmentId {
        self.assignment.shown.id
    }

    pub(crate) fn slot(&self) -> Slot<'_> {
        Slot {
            project: &self.context.path,
            directory: self.slot.clone(),
        }
    }

    /// What its commits say, with the results of the tasks if there are several. The merge needs
    /// neither of the two texts.
    fn messages(&self, summary: &str, short: Option<&str>, results: &[Member]) -> Messages {
        let tasks = self.assignment.tasks.iter().map(|task| {
            let reported = results.iter().find(|member| member.task == task.id);
            commits::Part {
                task: task.id,
                title: &task.title,
                result: reported.and_then(|member| member.result),
            }
        });
        let work = commits::Work {
            tasks: &tasks.collect::<Vec<_>>(),
            summary,
            short,
        };
        commits::messages(&self.context.config.commits, &work)
    }
}

impl Server {
    pub(crate) fn run(&self, job: &Job) {
        let id = job.id();
        info!(assignment = id.0, run = job.context.run.0, "run started");
        let mut cost = None;
        let worked = self.work(job, &mut cost);
        let stopped = self.stopped(&job.context);
        let mut report = self.state().runs[&job.context.owner].report.clone();
        let mut end = match (stopped, &report, worked) {
            (Some(RunEnd::Cancelled), ..) => RunEnd::Cancelled,
            // A result counts, even if the process had to be stopped afterwards. Saving it finds
            // out whether it needs a review.
            (_, Some(WorkerCall::SubmitWork { .. }), _) => RunEnd::Submitted,
            (_, Some(WorkerCall::AskQuestion { .. }), _) => RunEnd::Asked,
            (_, Some(WorkerCall::SubmitApproach { .. }), _) => RunEnd::ApproachSubmitted,
            (Some(stopped), ..) => stopped,
            (None, None, Ok(end)) => end,
            (None, None, Err(error)) => RunEnd::Failed(error.0),
        };
        if let Err(error) = self.save(job, &mut end, &mut report) {
            end = RunEnd::Failed(format!("The work could not be saved: {error}"));
        }
        info!(
            assignment = id.0,
            run = job.context.run.0,
            ?end,
            "run ended"
        );
        if let Err(error) = self.state().end_run(id, &end, report.as_ref(), cost) {
            warn!(%error, assignment = id.0, "could not record the end of a run");
        }
        self.compare_waiting(job.context.project);
        self.reconcile();
    }

    /// Commits the work, checks it and frees the slot. Nothing stays that was changed before the user
    /// has approved the approach.
    fn save(&self, job: &Job, end: &mut RunEnd, report: &mut Option<WorkerCall>) -> Result<()> {
        let saved = match (&*end, report) {
            (
                RunEnd::Submitted,
                Some(WorkerCall::SubmitWork {
                    outcome,
                    summary,
                    commit_text,
                    tasks,
                    ..
                }),
            ) => self
                .freeze(
                    job,
                    outcome,
                    &job.messages(summary, commit_text.as_deref(), tasks).work,
                )
                .map(|changed| *end = changed),
            _ => Ok(()),
        };
        if job.assignment.shown.is_before_approval() || *end == RunEnd::ApproachSubmitted {
            let base = self.state().store.assignment(job.id())?.base;
            job.slot().undo(job.id(), base.as_deref())?;
        }
        job.slot().release()?;
        saved
    }

    /// Turns the work into the commit that is reviewed, and returns how the run ended. If other work
    /// was merged since the work started, both are combined before anybody sees it. All its commits
    /// get the same message.
    pub(crate) fn freeze(&self, job: &Job, outcome: &mut Outcome, message: &str) -> Result<RunEnd> {
        let slot = job.slot();
        let stored = self.state().store.assignment(job.id())?;
        let (base, approval) = (stored.base.clone(), stored.approval.clone());
        let base = base.ok_or_else(|| Error("the work has no starting point".into()))?;
        // Trust the files more than the report.
        let merges = job.assignment.merges.as_deref();
        let path = &job.context.path;
        // Changes that the user approved must not disappear without a word.
        let is_lost = |integrated: &str| match &approval {
            Some(approval) => adapted::is_merged(path, integrated, approval).map(|is| !is),
            None => Ok(false),
        };
        let finished = match slot.finish(&base, merges, message)? {
            None if is_lost(&base)? => {
                let tree = worktree::tree(path, &base)?;
                let empty = worktree::commit_tree(&job.slot, &tree, &[&base], message)?;
                slot.detach(&empty)?;
                Some(empty)
            }
            finished => finished,
        };
        let saved = finished.clone().unwrap_or_else(|| base.clone());
        let saved = Changes::Saved {
            base: base.clone(),
            commit: saved,
        };
        self.state().set_changes(job.context.owner, saved);
        let Some(mut commit) = finished else {
            if *outcome == Outcome::Changed {
                *outcome = Outcome::NoChange;
            }
            return Ok(RunEnd::Submitted);
        };
        *outcome = Outcome::Changed;
        // Generated files that had conflicts when the worker got its work back. Git does not find
        // them again if nothing else was merged since.
        let mut stale = match &stored.compared {
            Some(known) if known.build_failed => {
                match generated::are_built(&job.slot, &commit, &known.stale)? {
                    true => Vec::new(),
                    false => known.stale.clone(),
                }
            }
            Some(known) => known.stale.clone(),
            None => Vec::new(),
        };
        let old_base = base;
        let mut base = old_base.clone();
        // The results for `commit`, once there are any.
        let mut checks: Option<Vec<Check>> = None;
        for round in 0.. {
            let integrated = worktree::integration(path)?;
            if integrated != base || !stale.is_empty() {
                let combined = match worktree::combine(&job.slot, &integrated, &commit)? {
                    Combined::Tree(tree) if stale.is_empty() => Ok(tree),
                    combined => {
                        let files = match combined {
                            Combined::Tree(_) => Vec::new(),
                            Combined::Conflict(files) => files,
                        };
                        match self.build_generated(job, &integrated, &commit, &stale) {
                            Ok(Some(Rebuilt::Tree(tree))) => Ok(tree),
                            Ok(Some(Rebuilt::Failed(note))) => Err((files, Some(note))),
                            Ok(None) => Err((files, None)),
                            Ok(Some(Rebuilt::Stopped)) => {
                                let stopped = self.stopped(&job.context);
                                return Ok(stopped.unwrap_or(RunEnd::Interrupted));
                            }
                            // The branch still has the work as it was handed in.
                            Err(error) => return Ok(RunEnd::Failed(error.0)),
                        }
                    }
                };
                let tree = match combined {
                    Ok(tree) => tree,
                    Err((files, note)) => {
                        let checks = checks.unwrap_or_default();
                        let mut compared = Compared {
                            integrated,
                            stale,
                            ..Compared::default()
                        };
                        let generated = job.context.config.generated.as_ref();
                        generated::record_conflicts(&mut compared, generated, files, note);
                        return self.goes_back(job, &old_base, [&base, &commit], &checks, compared);
                    }
                };
                stale.clear();
                if merges.is_none()
                    && tree == worktree::tree(path, &integrated)?
                    && !is_lost(&integrated)?
                {
                    *outcome = Outcome::NoChange;
                    return Ok(RunEnd::Submitted);
                }
                let is_checked = checks.is_some();
                let is_same = tree == worktree::tree(path, &commit)?;
                if is_checked && !is_same && round >= MAX_CHECKS {
                    break;
                }
                let parents: Vec<_> = [&*integrated].into_iter().chain(merges).collect();
                commit = worktree::commit_tree(&job.slot, &tree, &parents, message)?;
                // The branch keeps the work as it was handed in until this is recorded.
                slot.detach(&commit)?;
                base = integrated;
                if !is_same {
                    checks = None;
                }
            } else if checks.is_some() {
                break;
            }
            if checks.is_none() {
                let is_combined = base != old_base;
                if is_combined {
                    let text = "Other work was merged, so both are checked".into();
                    self.note(&job.context, What::Note { text });
                    if let Err(error) = self.setup(job) {
                        slot.discard()?;
                        let stopped = self.stopped(&job.context);
                        return Ok(stopped.unwrap_or(RunEnd::Failed(error.0)));
                    }
                }
                let checked = self.check(job)?;
                // What the checks left behind was not made by the worker.
                slot.discard()?;
                let Some(checked) = checked else {
                    return Ok(self.stopped(&job.context).unwrap_or(RunEnd::Interrupted));
                };
                // After a second failure in a row, the reviewer decides.
                let failed = match returned_for(&stored) {
                    Some(_) => None,
                    None => new_failure(&stored, &checked),
                };
                if let Some(failed) = failed {
                    let compared = Compared {
                        integrated: base.clone(),
                        tree: Some(worktree::tree(path, &commit)?),
                        fit: Fit::Misfit(failure(failed, !is_combined)),
                        checks: Some(checked.clone()),
                        ..Compared::default()
                    };
                    return self.goes_back(job, &old_base, [&base, &commit], &checked, compared);
                }
                checks = Some(checked);
            }
        }
        let checks = checks.unwrap_or_default();
        self.keep(job, &old_base, [&base, &commit], &checks, None)?;
        if let Some(approval) = approval {
            // The history names both versions, so both have to stay.
            worktree::keep(path, &commit)?;
            let work = self.state().store.assignment(job.id())?;
            let judged = adapted::judge(path, &job.context.config.review, &work, &approval);
            return Ok(RunEnd::Adapted(judged.end()));
        }
        let by_agent = self.agent_may_review(job, &base, &commit)?;
        let still_fails = returned_for(&stored).and_then(|command| {
            let mut failed = checks.iter().filter(|check| !check.passed);
            failed
                .find(|check| check.command == command)
                .or_else(|| new_failure(&stored, &checks))
        });
        Ok(match still_fails {
            Some(check) => RunEnd::StillFails {
                by_agent,
                command: check.command.clone(),
            },
            None => RunEnd::ForReview { by_agent },
        })
    }

    /// Records finished work. `work` is what it is based on now, and its commit.
    fn keep(
        &self,
        job: &Job,
        old_base: &str,
        work: [&str; 2],
        checks: &[Check],
        compared: Option<&Compared>,
    ) -> Result<()> {
        let [base, commit] = work;
        let id = job.id();
        self.state()
            .store
            .set_work(id, base, commit, checks, compared)?;
        // After a crash at this point, the next run of the worker does it.
        if base != old_base {
            worktree::move_work_branch(&job.context.path, id, commit)?;
        }
        Ok(())
    }

    /// Records work that does not fit what was merged since it started, or that fails a check.
    fn goes_back(
        &self,
        job: &Job,
        old_base: &str,
        work: [&str; 2],
        checks: &[Check],
        compared: Compared,
    ) -> Result<RunEnd> {
        self.keep(job, old_base, work, checks, Some(&compared))?;
        let misfit = compared.misfit().expect("it does not fit").clone();
        Ok(RunEnd::Outdated(Found::BeforeApproval, misfit))
    }

    /// Whether the work can be merged without the user. The planner only suggests it.
    fn agent_may_review(&self, job: &Job, base: &str, commit: &str) -> Result<bool> {
        let path = &job.context.path;
        let files = worktree::changed_files(path, base, commit)?;
        let suggested = {
            let state = self.state();
            let (_, graph) = state.store.graph(job.context.project)?;
            let mut tasks = job.assignment.tasks.iter();
            tasks.all(|task| graph.task(task.id).is_some_and(|task| task.agent_review))
        };
        Ok(suggested
            && !job.context.config.review.needs_human(&files)
            && worktree::diff(path, base, commit)?.len() <= MAX_DIFF)
    }

    pub(crate) fn run_review(&self, job: &Job) {
        let id = job.id();
        let mut cost = None;
        let reviewed = match job.context.role {
            Role::Comparer => self.agent_comparison(job, &mut cost),
            _ => self.agent_review(job, &mut cost),
        };
        let end = match (self.stopped(&job.context), reviewed) {
            // A decision counts, even if the process had to be stopped afterwards.
            (
                Some(RunEnd::Interrupted),
                Ok(end @ (RunEnd::Accepted | RunEnd::ChangesRequested(_))),
            ) => end,
            (Some(stopped), _) => stopped,
            (None, Ok(end)) => end,
            (None, Err(error)) => RunEnd::Failed(error.0),
        };
        info!(assignment = id.0, ?end, "review ended");
        if let Err(error) = self.state().end_run(id, &end, None, cost) {
            warn!(%error, assignment = id.0, "could not record the end of a review");
        }
        self.compare_waiting(job.context.project);
        self.reconcile();
    }

    fn decision_counts(&self, context: &Context) -> bool {
        matches!(self.stopped(context), None | Some(RunEnd::Interrupted))
    }

    fn agent_review(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let (id, context) = (job.id(), &job.context);
        let (review, requests, connected) = {
            let state = self.state();
            let connected = state.store.connected_requests(id)?;
            (
                state.review(id)?,
                state.store.agent_requests(id)?,
                connected,
            )
        };
        let workspace = &context.config.workspace;
        job.slot()
            .show(&review.commit, workspace, &job.max_build_output)?;
        self.report_own_output(job)?;
        let prompt = review_prompt(job, &review, &requests, &connected);
        let end = self.converse(context, None, &job.slot, &prompt, cost)?;
        let verdict = self.state().runs[&context.owner].verdict.clone();
        let Some(verdict) = verdict else {
            return Ok(end);
        };
        if self.decision_counts(context) {
            let store = &mut self.state().store;
            store.agent_review(id, &review.commit, &verdict)?;
        }
        Ok(if verdict.approved {
            RunEnd::Accepted
        } else if requests.len() + 1 >= MAX_ROUNDS {
            RunEnd::Failed(format!(
                "the reviewer still wants changes after {MAX_ROUNDS} rounds:\n{}",
                verdict.comment
            ))
        } else {
            RunEnd::ChangesRequested(verdict.comment)
        })
    }

    /// Lets an agent compare adapted work with what the user approved.
    fn agent_comparison(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let (work, context) = (&job.assignment, &job.context);
        let (Some(approval), Some(base), Some(commit)) = (&work.approval, &work.base, &work.commit)
        else {
            return Err(Error("the approved version is not known any more".into()));
        };
        // Found out again, because the settings or the commits can have changed since.
        let comparison = match adapted::judge(&context.path, &context.config.review, work, approval)
        {
            Judged::ForAgent(comparison) => comparison,
            judged => return Ok(RunEnd::Adapted(judged.end())),
        };
        // Without the changes of the worker, which could include instructions for agents.
        job.slot()
            .show(base, &context.config.workspace, &job.max_build_output)?;
        self.report_own_output(job)?;
        let mark = uuid::Uuid::new_v4().to_string();
        let prompt = adapted::prompt(work, approval, &comparison, &mark);
        let end = self.converse(context, None, &job.slot, &prompt, cost)?;
        let verdict = self.state().runs[&context.owner].verdict.clone();
        // A decision counts only if the turn also ended normally.
        let Some(verdict) = verdict.filter(|_| end == RunEnd::Incomplete) else {
            return Ok(end);
        };
        if self.decision_counts(context) {
            let store = &mut self.state().store;
            store.agent_review(job.id(), commit, &verdict)?;
        }
        Ok(match verdict.approved {
            true => RunEnd::Accepted,
            false => RunEnd::ChangesRequested(verdict.comment),
        })
    }

    /// Runs the project's checks in the slot. Returns nothing if the run was stopped.
    fn check(&self, job: &Job) -> Result<Option<Vec<Check>>> {
        let mut checks = Vec::new();
        let directory = self.run_directory(job.context.run)?;
        for (index, text) in job.context.config.checks.commands.iter().enumerate() {
            let log = check_log(index);
            // Checks can run several times in a run, and only the last results count.
            if let Err(error) = fs::remove_file(directory.join(&log))
                && error.kind() != ErrorKind::NotFound
            {
                return Err(error.into());
            }
            let Some(check) = self.run_command(job, text, &log)? else {
                return Ok(None);
            };
            checks.push(check);
        }
        Ok(Some(checks))
    }

    /// Runs a command of the project in the slot, and keeps the end of its output. `log` is the file
    /// for all of it. Returns nothing if the run was stopped.
    pub(crate) fn run_command(&self, job: &Job, text: &str, log: &str) -> Result<Option<Check>> {
        let _turn = self.turn(&job.context, text);
        let mut shown = Shown::begin(self, job, text);
        let command = heavy(&format!("exec 2>&1\n{text}"), &job.slot);
        let mut output = VecDeque::new();
        let keep = |line: &str| {
            shown.output.push(line);
            output.push_back(text::clean(line));
            if output.len() > CHECK_LINES {
                output.pop_front();
            }
            false
        };
        let status = self.supervise(&job.context, command, "", log, keep)?;
        let Some(status) = status.filter(|_| self.stopped(&job.context).is_none()) else {
            return Ok(None);
        };
        shown.end(status.success());
        Ok(Some(Check {
            command: text.to_owned(),
            passed: status.success(),
            output: Vec::from(output).join("\n"),
        }))
    }

    pub(crate) fn run_merge(&self, job: &Job) {
        let id = job.id();
        let merged = self.merge(job);
        let end = match (merged, self.stopped(&job.context)) {
            // It cannot be taken back any more.
            (Ok(RunEnd::Merged), _) => RunEnd::Merged,
            (_, Some(stopped)) => stopped,
            (Ok(end), None) => end,
            (Err(error), None) => RunEnd::Failed(error.0),
        };
        info!(assignment = id.0, ?end, "merge ended");
        if end == RunEnd::Merged
            && let Err(error) = worktree::delete_work_branch(&job.context.path, id)
        {
            warn!(%error, "could not delete a merged branch");
        }
        if let Err(error) = self.state().end_run(id, &end, None, None) {
            warn!(%error, assignment = id.0, "could not record the end of a merge");
        }
        let project = self.state().store.project(job.context.project);
        if end == RunEnd::Merged
            && let Err(error) = project.and_then(|project| self.follow_main_of(&project))
        {
            warn!(%error, "could not look at the main branch");
        }
        self.compare_waiting(job.context.project);
        self.reconcile();
    }

    /// Brings approved work into the integration branch. Safe to repeat after a crash.
    fn merge(&self, job: &Job) -> Result<RunEnd> {
        let work = &job.assignment;
        match self.try_merge(job)? {
            Tried::Merged => {}
            Tried::Fits { integrated, merged } => {
                worktree::move_integration(&job.context.path, &integrated, &merged)?;
            }
            Tried::Misfit(misfit) => {
                let found = if work.merges.is_some() && work.merges == work.commit {
                    Found::NewOnMain
                } else {
                    Found::AfterApproval
                };
                return Ok(RunEnd::Outdated(found, misfit));
            }
            Tried::Stopped => return Ok(RunEnd::Interrupted),
        }
        Ok(RunEnd::Merged)
    }

    /// Finds out in the worktree for merges whether finished work can be merged, and records it.
    fn try_merge(&self, job: &Job) -> Result<Tried> {
        let (slot, context) = (job.slot(), &job.context);
        let path = &context.path;
        let work = &job.assignment;
        let commit = work.commit.as_deref();
        let commit = commit.ok_or_else(|| Error("there is no finished work".into()))?;
        let workspace = &context.config.workspace;
        let integrated = slot.show_integration(workspace, &job.max_build_output)?;
        self.report_own_output(job)?;
        let mut compared = Compared {
            integrated: integrated.clone(),
            stale: stale_of(work),
            ..Compared::default()
        };
        let record = |compared: &Compared| {
            let mut state = self.state();
            state.store.set_compared(job.id(), commit, compared)
        };
        if slot.contains(commit)? {
            record(&compared)?;
            return Ok(Tried::Merged);
        }
        let message = job.messages("", None, &work.shown.group).merge;
        // The generated files that were built again.
        let mut rebuilt = Vec::new();
        let generated = context.config.generated.as_ref();
        let merged = match slot.merge(commit, &message)? {
            Merge::Commit(merged) if compared.stale.is_empty() => merged,
            merged => {
                let files = match merged {
                    Merge::Commit(_) => Vec::new(),
                    Merge::Conflict(files) => files,
                };
                let stale = &compared.stale;
                let built = match self.build_generated(job, &integrated, commit, stale)? {
                    Some(Rebuilt::Tree(tree)) => {
                        rebuilt = [&files[..], stale].concat();
                        let parents = [&*integrated, commit];
                        let merged = worktree::commit_tree(&job.slot, &tree, &parents, &message)?;
                        slot.detach(&merged)?;
                        Ok(merged)
                    }
                    Some(Rebuilt::Stopped) => return Ok(Tried::Stopped),
                    Some(Rebuilt::Failed(note)) => Err(Some(note)),
                    None => Err(None),
                };
                match built {
                    Ok(merged) => merged,
                    Err(note) => {
                        let misfit =
                            generated::record_conflicts(&mut compared, generated, files, note);
                        record(&compared)?;
                        return Ok(Tried::Misfit(misfit));
                    }
                }
            }
        };
        // Without other work in between, this is what was checked before the review.
        if merged != commit && !context.config.checks.commands.is_empty() {
            let tree = worktree::tree(path, &merged)?;
            let adds_nothing = tree == worktree::tree(path, &integrated)?;
            let known = known_checks(work, path, &tree, &context.config.checks.commands)?;
            let checks = match known {
                _ if adds_nothing => Vec::new(),
                Some(known) => known,
                None => {
                    self.setup(job)?;
                    let Some(checks) = self.check(job)? else {
                        return Ok(Tried::Stopped);
                    };
                    checks
                }
            };
            compared.tree = Some(tree);
            let failed = new_failure(work, &checks).map(|check| failure(check, false));
            compared.checks = Some(checks);
            if let Some(misfit) = failed {
                if let Some(generated) = generated.filter(|_| !rebuilt.is_empty()) {
                    generated::record_outdated(&mut compared, &rebuilt, &generated.command);
                }
                compared.fit = Fit::Misfit(misfit.clone());
                record(&compared)?;
                return Ok(Tried::Misfit(misfit));
            }
        }
        record(&compared)?;
        Ok(Tried::Fits { integrated, merged })
    }

    /// Checks work that waits for the user's review together with what was merged since.
    pub(crate) fn run_check(&self, job: &Job) {
        let id = job.id();
        let tried = self.try_merge(job);
        let end = match (self.stopped(&job.context), tried) {
            (Some(stopped), _) => stopped,
            (None, Ok(Tried::Fits { .. } | Tried::Merged)) => RunEnd::StillFits,
            (None, Ok(Tried::Misfit(misfit))) => RunEnd::Outdated(Found::BeforeApproval, misfit),
            (None, Ok(Tried::Stopped)) => RunEnd::Interrupted,
            (None, Err(error)) => RunEnd::Failed(error.0),
        };
        info!(assignment = id.0, ?end, "check of waiting work ended");
        if let RunEnd::Failed(problem) = &end
            && let Err(error) = self.not_checked(&job.assignment, problem)
        {
            warn!(%error, assignment = id.0, "could not record a failed check");
        }
        if let Err(error) = self.state().end_run(id, &end, None, None) {
            warn!(%error, assignment = id.0, "could not record the end of a check");
        }
        self.compare_waiting(job.context.project);
        self.reconcile();
    }

    /// Keeps why work could not be checked. It is tried again when something else is merged.
    fn not_checked(&self, work: &StoredAssignment, problem: &str) -> Result<()> {
        if let (Some(commit), Some(mut compared)) = (&work.commit, work.compared.clone()) {
            compared.fit = Fit::Unchecked(problem.to_owned());
            let mut state = self.state();
            (state.store).set_compared(work.shown.id, commit, &compared)?;
        }
        Ok(())
    }

    /// Compares finished work in all open projects with what was merged since.
    pub(crate) fn compare_all(&self) {
        let projects = self.state().open_projects();
        for project in projects {
            self.compare_waiting(project);
        }
    }

    /// Finds out which work that waits for the user's review does not fit the integration branch
    /// any more. Conflicts are found at once. Whether the checks still pass is only known after a
    /// run. Safe to repeat, and does nothing if the branch did not move.
    pub(crate) fn compare_waiting(&self, project: ProjectId) {
        if let Err(error) = self.try_compare(project) {
            warn!(%error, project = project.0, "could not compare the waiting work");
        }
    }

    fn try_compare(&self, project: ProjectId) -> Result<()> {
        let (path, waiting) = {
            let state = self.state();
            let assignments = state.store.assignments(project)?.into_iter();
            let waiting = assignments.filter(|work| {
                work.shown.state == AssignmentState::InReview
                    // It is compared again when this run ends.
                    && !state.runs.contains_key(&Owner::Assignment(work.shown.id))
            });
            let waiting: Vec<_> = waiting.collect();
            (state.store.project(project)?.path, waiting)
        };
        if waiting.is_empty() {
            return Ok(());
        }
        let integrated = worktree::integration(&path)?;
        for work in waiting {
            let id = work.shown.id;
            if let Err(error) = self.compare(&path, &integrated, &work) {
                warn!(%error, assignment = id.0, "could not compare finished work");
            }
        }
        Ok(())
    }

    fn compare(&self, path: &Path, integrated: &str, work: &StoredAssignment) -> Result<()> {
        let id = work.shown.id;
        let (Some(base), Some(commit)) = (&work.base, &work.commit) else {
            return Ok(());
        };
        let known = work.compared.as_ref();
        let known = known.filter(|known| known.integrated == integrated);
        if known.is_some_and(|known| known.misfit().is_none() || !may_go_back(work.misfits))
            || known.is_none() && base == integrated
        {
            return Ok(());
        }
        let compared = match known {
            // A crash kept it from going back.
            Some(known) => known.clone(),
            None => {
                let config = self.state().project_config(path)?.config;
                let generated = config.generated.as_ref();
                compare(
                    path,
                    integrated,
                    commit,
                    work,
                    &config.checks.commands,
                    generated,
                )?
            }
        };
        let is_merged = work.merges.is_none()
            // Otherwise the user has to see that nothing is left of what they approved.
            && work.approval.is_none()
            && compared.tree.as_deref() == Some(&*worktree::tree(path, integrated)?);
        let mut state = self.state();
        if state.runs.contains_key(&Owner::Assignment(id)) {
            return Ok(());
        }
        if is_merged {
            if state.store.already_merged(id, commit)? {
                state.assignment_changed(id, "All its changes are merged already")?;
                state.work_ended(id, &RunEnd::Submitted)?;
            }
            return Ok(());
        }
        let Some(misfit) = compared.misfit() else {
            if state.store.set_compared(id, commit, &compared)? {
                state.assignment_updated(id)?;
            }
            return Ok(());
        };
        let goes_back = state.store.misfit(id, commit, &compared)?;
        let now = state.store.assignment(id)?;
        // Otherwise the user decided in the meantime, or knows about it already.
        if goes_back || now.shown.problem.is_some() && work.shown.problem != now.shown.problem {
            state.assignment_changed(id, &misfit_message(misfit, goes_back))?;
        }
        Ok(())
    }

    fn work(&self, job: &Job, cost: &mut Option<f64>) -> Result<RunEnd> {
        let id = job.id();
        let (workspace, limit) = (&job.context.config.workspace, &job.max_build_output);
        let commit = job.assignment.commit.as_deref();
        let mut message = job.assignment.prompt.clone();
        if let Some(approval) = &job.assignment.approval {
            // The branch is about to leave it. Without it, the user decides later.
            if let Err(error) = worktree::keep(&job.context.path, &approval.commit) {
                warn!(%error, assignment = id.0, "could not keep the approved version");
            }
        }
        if let Some(commit) = commit.filter(|_| job.assignment.outdated) {
            let base = self.apply_again(job, commit)?;
            if job.assignment.base.is_none() {
                self.setup(job)?;
            }
            self.state().store.set_base(id, &base)?;
        } else if let Some(base) = &job.assignment.base
            && job.assignment.shown.is_before_approval()
        {
            // A crash can have left changes on the branch.
            job.slot().start_at(id, base, workspace, limit)?;
        } else if let Some(base) = &job.assignment.base {
            if let Some(commit) = commit {
                worktree::repair_work_branch(&job.context.path, id, base, commit)?;
            }
            job.slot().resume(id, workspace, limit)?;
        } else if let Some(read) = &job.assignment.approach_base {
            let base = job.slot().start(id, workspace, limit)?;
            if base != *read {
                self.setup(job)?;
                let files = worktree::changed_files(&job.context.path, read, &base)?;
                let merged = approach::merged_since(&files);
                message = [Some(message), merged]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("\n\n");
            }
            // Together, so that a crash before this starts from the beginning, and one after it does
            // not lose what the worker has to know.
            let store = &mut self.state().store;
            store.begin_approved(id, &base, &message)?;
        } else {
            let base = job.slot().start(id, workspace, limit)?;
            self.setup(job)?;
            // Only now, so that an interrupted setup starts from the beginning.
            self.state().store.set_base(id, &base)?;
        }
        self.report_own_output(job)?;
        let checks = &job.context.config.checks.commands;
        let answers = self.state().store.answers(id)?;
        let introduction = self.introduction(job)?;
        let session = job.assignment.session.as_deref();
        let is_new = session.is_none() || introduction.is_some();
        if let Some(why) = job.why_new {
            let text = why.into();
            self.note(&job.context, What::Note { text });
        }
        // The last step before the agent starts. What is sent from now on interrupts it.
        let messages = self.state().take_messages(id)?;
        for message in messages.iter().filter(|m| m.delivered_at.is_none()) {
            let text = steer::line(message);
            self.note(&job.context, What::Note { text });
        }
        let message = steer::prompt(&message, &messages, is_new);
        let prompt = prompt(job, introduction, &message, checks, &answers);
        self.converse(&job.context, session, &job.slot, &prompt, cost)
    }

    /// Tells the user if their own build output is above the limit for worktrees.
    fn report_own_output(&self, job: &Job) -> Result<()> {
        match job.max_build_output.problem() {
            Some(problem) => self
                .state()
                .report_own_output(job.context.project, &problem),
            None => Ok(()),
        }
    }

    /// What a session has to know first if it goes on from an earlier task.
    fn introduction(&self, job: &Job) -> Result<Option<String>> {
        let work = &job.assignment;
        let Some(earlier) = work.learned_from.filter(|_| work.is_new_to_session) else {
            return Ok(None);
        };
        if work.session.is_none() {
            return Ok(None);
        }
        let (seen, base) = {
            let store = &self.state().store;
            (store.seen_by(earlier)?, store.assignment(job.id())?.base)
        };
        let (Some((read, start, end)), Some(base)) = (seen, base) else {
            return Ok(Some(reuse::introduction(&[])));
        };
        let changed = |from: &str, to: &str| worktree::changed_files(&job.context.path, from, to);
        // First what the daemon combined the earlier work with, then what was merged after it.
        let files = changed(&read, &start).and_then(|mut files| {
            files.extend(changed(&end, &base)?);
            Ok(files.into_iter().collect::<BTreeSet<_>>())
        });
        let files = files.unwrap_or_else(|error| {
            warn!(%error, assignment = job.id().0, "could not find what other work has changed");
            BTreeSet::new()
        });
        let files: Vec<_> = files.into_iter().collect();
        Ok(Some(reuse::introduction(&files)))
    }

    pub(crate) fn setup(&self, job: &Job) -> Result<()> {
        for text in &job.context.config.workspace.setup {
            let _turn = self.turn(&job.context, text);
            let mut shown = Shown::begin(self, job, text);
            let command = heavy(text, &job.slot);
            let mut last = String::new();
            let show = |line: &str| {
                shown.output.push(line);
                last = text::clean(line);
                false
            };
            let status = self.supervise(&job.context, command, "", "setup.log", show)?;
            let has_worked = status.is_some_and(|status| status.success());
            if self.stopped(&job.context).is_none() {
                shown.end(has_worked);
            }
            if !has_worked {
                let errors = tail(
                    &self
                        .paths
                        .runs()
                        .join(job.context.run.0.to_string())
                        .join(ERRORS),
                )
                .unwrap_or(last);
                return Err(Error(format!(
                    "The setup command `{text}` failed: {errors}"
                )));
            }
        }
        Ok(())
    }

    /// Brings the runs in line with what the projects want: stops those that have to end, and
    /// starts new ones where there is room. Safe to call at any time.
    pub(crate) fn reconcile(&self) {
        let mut state = self.state();
        match state.runs_to_stop() {
            Ok(processes) => {
                for process in processes {
                    thread::spawn(move || {
                        if let Err(error) = process::stop(&process, GRACE) {
                            warn!(%error, pid = process.pid, "could not stop an agent");
                        }
                    });
                }
            }
            Err(error) => warn!(%error, "could not check which runs have to stop"),
        }
        // First, because a question that cannot be answered now lets the agent go on.
        loop {
            match state.start_architect(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run_architect(job));
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start the architect");
                    break;
                }
            }
        }
        loop {
            match state.start_planner(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run_planner(job));
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start a planner");
                    break;
                }
            }
        }
        loop {
            match state.start_idea_turn(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || server.run_idea_turn(&job));
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start the agent of an idea");
                    break;
                }
            }
        }
        loop {
            match state.start_merge(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || match job.assignment.shown.state {
                        AssignmentState::InReview => server.run_check(&job),
                        _ => server.run_merge(&job),
                    });
                }
                Ok(None) => break,
                Err(error) => {
                    warn!(%error, "could not start a merge");
                    break;
                }
            }
        }
        loop {
            match state.start_next(&self.paths) {
                Ok(Some(job)) => {
                    let server = self.clone();
                    thread::spawn(move || match job.context.role {
                        role if role.is_judge() => server.run_review(&job),
                        _ => server.run(&job),
                    });
                }
                Ok(None) => return,
                Err(error) => return warn!(%error, "could not start work"),
            }
        }
    }

    /// Looks for commits that the user made on the main branch.
    pub(crate) fn follow_main(&self) {
        let projects = {
            let state = self.state();
            let projects = state.open_projects().into_iter();
            let projects = projects.filter_map(|id| state.store.project(id).ok());
            projects.collect::<Vec<_>>()
        };
        for project in projects {
            if let Err(error) = self.follow_main_of(&project) {
                warn!(%error, project = project.id.0, "could not look at the main branch");
            }
        }
    }

    /// Finds out what the main branch and the integration branch do not have of each other.
    pub(crate) fn follow_main_of(&self, project: &StoredProject) -> Result<()> {
        let path = &project.path;
        let config = self.state().project_config(path)?.config;
        let main = repository::main_branch(path, config.main_branch.as_deref())?;
        let on_main = match &main {
            Some(main) => worktree::tip(path, main)?,
            None => None,
        };
        let integrated = worktree::tip(path, INTEGRATION)?;
        self.look_for_instructions(project, integrated.as_deref());
        // Without an integration branch, the next work starts from the newest commit anyway.
        if let (Some(main), Some(commit), Some(integrated)) = (&main, &on_main, &integrated)
            && !worktree::is_ancestor(path, commit, integrated)?
        {
            self.state().sync(project.id, main, commit)?;
        }
        self.look_at_merged(project, (main, on_main, integrated))
    }

    /// Tells the clients what waits for the main branch, if one of the two branches has moved.
    fn look_at_merged(&self, project: &StoredProject, branches: Branches) -> Result<()> {
        if self.state().merged.get(&project.id).map(|(known, _)| known) == Some(&branches) {
            return Ok(());
        }
        let (main, on_main, integrated) = &branches;
        // Read after the branches, so it knows everything that they have.
        let finished = self.state().store.finished_work(project.id)?;
        let found = match integrated {
            Some(commit) => promote::missing(&project.path, on_main.as_deref(), commit, &finished)?,
            None => None,
        };
        let mut state = self.state();
        let ready = match (found, integrated) {
            (Some(missing), Some(commit)) => Some(ReadyForMain {
                main: main.clone(),
                commit: commit.clone(),
                commits: missing.commits,
                work: state.merged_work(project.id, &missing.tasks)?,
            }),
            _ => None,
        };
        let before = state.merged.insert(project.id, (branches, ready.clone()));
        if before.and_then(|(_, ready)| ready) != ready {
            state.announce(project.id)?;
        }
        Ok(())
    }

    /// Brings merged work into the main branch for the user, without the state's lock.
    pub(crate) fn promote(&self, path: &Path, commit: &str) -> Result<Reply> {
        let project = self.state().locate(path)?;
        let valid = self.state().project_config(&project.path);
        let promoted = valid.and_then(|valid| {
            let main = valid.config.main_branch;
            promote::promote(&project.path, main.as_deref(), Some(commit))
        });
        let reply = match promoted {
            Ok(promoted) => {
                let text = promoted.to_string();
                if promoted.commits > 0 {
                    self.state()
                        .log(project.id, &format!("You promoted: {text}"))?;
                }
                Reply::Promoted {
                    has_moved: promoted.commits > 0,
                    text,
                }
            }
            Err(error) => Reply::Promoted {
                has_moved: false,
                text: error.0,
            },
        };
        if let Err(error) = self.follow_main_of(&project) {
            warn!(%error, project = project.id.0, "could not look at the main branch");
        }
        Ok(reply)
    }

    /// Ends all runs and waits for them. They continue when the daemon runs again.
    pub(crate) fn stop_all(&self) {
        let ids: Vec<_> = {
            let mut state = self.state();
            state.closing = true;
            state.runs.keys().copied().collect()
        };
        ids.into_iter()
            .for_each(|id| self.stop(id, Stop::Interrupt));
        let deadline = Instant::now() + GRACE * 3;
        while !self.state().runs.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A command that has a turn, with a lower priority. What it starts needs no turn of its own.
fn heavy(script: &str, directory: &Path) -> Command {
    let mut command = Command::new("nice");
    command
        .args(["-n", &turns::command::NICE.to_string()])
        .args(["sh", "-c", script])
        .env(turns::HELD, "1")
        .current_dir(directory);
    command
}

/// A command of the project that the user sees while it runs.
struct Shown<'a> {
    server: &'a Server,
    context: &'a Context,
    entry: Entry,
    output: Collected,
}

impl<'a> Shown<'a> {
    fn begin(server: &'a Server, job: &'a Job, command: &str) -> Self {
        let what = What::Command {
            command: text::target(command),
            state: CallState::Running,
            output: Output::default(),
        };
        let context = &job.context;
        let entry = server.note(context, what);
        let output = Collected::default();
        Self {
            server,
            context,
            entry,
            output,
        }
    }

    fn end(mut self, has_worked: bool) {
        if let What::Command { state, output, .. } = &mut self.entry.what {
            *state = match has_worked {
                true => CallState::Worked,
                false => CallState::Failed,
            };
            *output = self.output.output();
        }
        self.entry.end(now());
        self.server.update_note(self.context, &self.entry);
    }
}

/// Finds out what is known about finished work and the newest integrated commit without running
/// anything.
fn compare(
    path: &Path,
    integrated: &str,
    commit: &str,
    work: &StoredAssignment,
    checks: &[String],
    generated: Option<&Generated>,
) -> Result<Compared> {
    let mut compared = Compared {
        integrated: integrated.to_owned(),
        fit: Fit::Unknown,
        stale: stale_of(work),
        ..Compared::default()
    };
    let tree = match worktree::combine(path, integrated, commit) {
        Ok(Combined::Tree(tree)) if compared.stale.is_empty() => tree,
        Ok(Combined::Conflict(files))
            if generated::needs_worker(generated, &compared.stale, &files) =>
        {
            generated::record_conflicts(&mut compared, generated, files, None);
            return Ok(compared);
        }
        // Only generated files are outdated. The run that checks the work builds them again.
        Ok(_) => return Ok(compared),
        Err(error) => {
            compared.fit = Fit::Unchecked(error.0);
            return Ok(compared);
        }
    };
    let known = known_checks(work, path, &tree, checks)?;
    if known.is_some() || checks.is_empty() {
        let misfit = known
            .as_deref()
            .and_then(|checks| new_failure(work, checks));
        compared.fit = misfit.map_or(Fit::Fits, |check| Fit::Misfit(failure(check, false)));
        compared.checks = known;
    }
    compared.tree = Some(tree);
    Ok(compared)
}

/// The generated files of finished work that have to be built before it can be merged.
fn stale_of(work: &StoredAssignment) -> Vec<String> {
    let compared = work.compared.as_ref();
    compared.map_or_else(Vec::new, |compared| compared.stale.clone())
}

/// The results of these commands for the same files, if they ran before.
fn known_checks(
    work: &StoredAssignment,
    path: &Path,
    tree: &str,
    commands: &[String],
) -> Result<Option<Vec<Check>>> {
    let compared = work.compared.as_ref();
    let compared = compared.filter(|compared| compared.tree.as_deref() == Some(tree));
    let mut known = compared.and_then(|compared| compared.checks.as_ref());
    if known.is_none()
        && let Some(commit) = &work.commit
        && worktree::tree(path, commit)? == tree
    {
        known = Some(&work.checks);
    }
    let known = known.filter(|checks| checks.iter().map(|check| &check.command).eq(commands));
    Ok(known.cloned())
}

/// A failure that the reviewer did not see. All others were accepted with the work.
fn new_failure<'a>(work: &StoredAssignment, checks: &'a [Check]) -> Option<&'a Check> {
    let accepted =
        |check: &Check| (work.checks.iter()).any(|c| !c.passed && c.command == check.command);
    checks
        .iter()
        .find(|check| !check.passed && !accepted(check))
}

/// The check because of which the worker got its work back, if that was the reason. A review since
/// then starts from the beginning.
fn returned_for(work: &StoredAssignment) -> Option<&str> {
    match work.compared.as_ref()?.misfit()? {
        Misfit::Check { command, .. } => Some(command),
        Misfit::Conflicts(_) => None,
    }
}

/// `alone` says that no other work was merged.
fn failure(check: &Check, alone: bool) -> Misfit {
    Misfit::Check {
        command: check.command.clone(),
        output: check.output.clone(),
        alone,
    }
}

fn review_prompt(job: &Job, review: &Review, requests: &[String], connected: &[String]) -> String {
    let assignment = &job.assignment;
    let shown = &assignment.shown;
    let mut parts = vec![format!("The task: {}", shown.title)];
    parts.push(assignment.description.clone());
    parts.extend(job.decisions.clone());
    if !shown.group.is_empty() {
        parts.push(
            "One worker did these tasks together, and its report begins with the result of each. \
             Check every task that was done. One that was not done opens again after the merge, so \
             that alone is no reason to request changes."
                .into(),
        );
    }
    parts.extend(job.images.clone());
    parts.extend(approach::agreed(shown));
    parts.extend(steer::for_reviewer(&shown.messages));
    let summary = shown.summary.as_deref().unwrap_or_default();
    if let Some(decision) = &shown.decision {
        parts.push(format!(
            "What the worker decided because of its research (not a decision of the user):\n\n{decision}"
        ));
    }
    parts.push(format!("The worker reports:\n\n{summary}"));
    for request in requests {
        parts.push(format!("An earlier review requested:\n\n{request}"));
    }
    for request in connected {
        parts.push(format!(
            "A connected agent (not the user) requested:\n\n{request}"
        ));
    }
    for check in &review.checks {
        let (command, output) = (&check.command, &check.output);
        parts.push(match check.passed {
            true => format!("The check `{command}` passed."),
            false => format!("The check `{command}` failed:\n\n{output}"),
        });
    }
    parts.extend(shown.problem.clone());
    parts.push(format!("The changes:\n\n{}", review.diff));
    parts.join("\n\n")
}

/// What the agent reads. `message` is what is new. A new session needs everything that is known about
/// the task. So does one that goes on from an earlier task, after the `introduction`.
fn prompt(
    job: &Job,
    introduction: Option<String>,
    message: &str,
    checks: &[String],
    answers: &[Answered],
) -> String {
    let assignment = &job.assignment;
    if assignment.session.is_some() && introduction.is_none() {
        // The images are named again, because the user may have changed them since.
        let rule = approach::rule(&assignment.shown, false).map(str::to_owned);
        let parts = [Some(message.to_owned()), job.images.clone(), rule];
        return parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
    }
    let mut parts = match &*assignment.tasks {
        [] | [_] => vec![assignment.shown.title.clone()],
        tasks => vec![format!(
            "You have {} tasks that belong together. Do them in the order below, and hand them in \
             together: call submit_work once, with the result of each task in `tasks`. If one of \
             them cannot be done, finish the others and say why.",
            tasks.len()
        )],
    };
    parts.splice(0..0, introduction);
    parts.push(assignment.description.clone());
    parts.extend(job.decisions.clone());
    parts.extend(job.images.clone());
    if !checks.is_empty() {
        parts.push(format!(
            "Choreographer runs these checks when you hand in the work, and a failure comes back \
             to you:\n\n{}\n\nWhile you work, run only the tests that belong to your change, and \
             not these complete commands, unless the task is about them or its instructions ask \
             for it.",
            checks.join("\n")
        ));
    }
    for one in answers {
        let from = one.by.as_ref();
        let from = from.map_or_else(String::new, |by| format!(" from {by}"));
        let (question, answer) = (&one.question, &one.answer);
        let mut text = format!("Earlier question: {question}\nAnswer{from}: {answer}");
        if let Some(explanation) = one.by.as_ref().and_then(SettledBy::explanation) {
            text += &format!("\n{explanation}");
        }
        parts.push(text);
    }
    parts.extend(approach::known(&assignment.shown));
    let progress = &assignment.shown.progress;
    if !progress.steps.is_empty() {
        let mut text = String::from("The progress that was reported so far:");
        for (index, step) in progress.steps.iter().enumerate() {
            let mark = if index < progress.done { "x" } else { " " };
            text += &format!("\n- [{mark}] {step}");
        }
        if let Some(note) = progress.notes.last() {
            text += &format!("\nThe last note: {}", note.text);
        }
        parts.push(text);
    }
    parts.push(message.to_owned());
    parts.extend(approach::rule(&assignment.shown, true).map(str::to_owned));
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::State;
    use crate::server::tests::state;
    use crate::store::{By, Change};
    use choreographer_client::Paths;
    use choreographer_core::approach::ApproachSetting;
    use choreographer_core::graph::{Author, Edit, Part as GraphPart, Reference};
    use choreographer_core::question::{Answer, Part};

    struct Worker {
        _temp: tempfile::TempDir,
        paths: Paths,
        state: State,
        id: AssignmentId,
    }

    impl Worker {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let (paths, mut state) = state(temp.path());
            let project = state.store.project_at(temp.path()).unwrap().id;
            let always = ApproachSetting::Always;
            let id = state.store.add_task(project, "Title", "Text", always);
            Self {
                id: id.unwrap(),
                _temp: temp,
                paths,
                state,
            }
        }

        /// A run that ends in this way, after a session began or in a new one.
        fn run(&mut self, has_session: bool, end: &RunEnd, report: Option<&WorkerCall>) -> Job {
            let owner = Owner::Assignment(self.id);
            let session = has_session.then_some("session");
            let provider = crate::config::Provider::Claude;
            self.state
                .store
                .set_session(owner, provider, session)
                .unwrap();
            let work = self.state.store.assignment(self.id).unwrap();
            let project = self.state.store.project(work.project).unwrap();
            let job = self.state.job(&self.paths, project, work, Some(1)).unwrap();
            self.state.end_run(self.id, end, report, None).unwrap();
            job
        }

        /// What the worker is told in a session that goes on, and in a new one.
        fn prompts(&mut self) -> [String; 2] {
            [true, false].map(|has_session| {
                let job = self.run(has_session, &RunEnd::Interrupted, None);
                prompt(
                    &job,
                    None,
                    &job.assignment.prompt,
                    &["make test".into()],
                    &[],
                )
            })
        }

        fn hand_in(&mut self, text: &str) {
            let call = WorkerCall::SubmitApproach {
                text: text.into(),
                parts: vec![Part::new("Which side?", &["left", "right"])],
            };
            self.run(true, &RunEnd::ApproachSubmitted, Some(&call));
        }
    }

    #[test]
    fn a_worker_knows_whether_its_approach_is_approved_also_in_a_new_session() {
        let mut worker = Worker::new();
        let id = worker.id;
        let first = worker.run(false, &RunEnd::Interrupted, None);
        let first = prompt(&first, None, "", &["make test".into()], &[]);
        assert!(first.starts_with("Title\n\nText\n\n"), "{first}");
        assert!(first.contains("make test"), "{first}");
        assert!(first.ends_with("arrives as the next message."), "{first}");

        worker.hand_in("Plan A");
        let store = &mut worker.state.store;
        store
            .comment_approach(id, 1, "Simpler", &[], By::User)
            .unwrap();
        let [same, new] = worker.prompts();
        for told in [&same, &new] {
            assert!(told.contains("Simpler"), "{told}");
            assert!(told.contains("submit_approach"), "{told}");
        }
        assert!(new.contains("Plan A") && !same.contains("Plan A"), "{same}");

        worker.hand_in("Plan B");
        let store = &mut worker.state.store;
        store
            .approve_approach(id, 2, &[Answer::option(2)], By::User)
            .unwrap();
        let [same, new] = worker.prompts();
        for told in [&same, &new] {
            assert!(told.contains("approved your approach"), "{told}");
            assert!(told.contains("right"), "{told}");
            assert!(!told.contains("submit_approach"), "{told}");
        }
        for text in [
            "Text",
            "The user approved this approach",
            "Plan B",
            "Which side?",
        ] {
            assert!(new.contains(text), "{text}: {new}");
        }
        assert!(!new.contains("Plan A"), "{new}");

        let job = worker.run(true, &RunEnd::Interrupted, None);
        let review = Review {
            assignment: id,
            commit: "c".into(),
            checks: Vec::new(),
            diff: "+new".into(),
            was_reviewed: false,
        };
        let told = review_prompt(&job, &review, &[], &["Shorter".into()]);
        for text in [
            "the user agreed to this approach",
            "Plan B",
            "right",
            "+new",
            "(not the user) requested:\n\nShorter",
        ] {
            assert!(told.contains(text), "{text}: {told}");
        }
    }

    #[test]
    fn a_worker_reads_the_decisions_of_an_idea_once() {
        let mut worker = Worker::new();
        let [_, without] = worker.prompts();
        assert!(!without.contains("Decisions about"), "{without}");

        let store = &mut worker.state.store;
        let project = store.assignment(worker.id).unwrap().project;
        let idea = store.start_idea(project, "Trains", &[]).unwrap();
        for (text, by) in [
            ("Only fast ones", Author::User),
            ("SQLite", Author::Planner),
        ] {
            store.add_decision(project, idea, text, by, None).unwrap();
        }
        let draft = [Edit::AddTask {
            key: "a".into(),
            milestone: None,
            title: "Whole".into(),
            description: "x".into(),
            depends_on: Vec::new(),
        }];
        store.set_idea_draft(project, idea, &draft).unwrap();
        let task = store.plan_idea(project, idea, &draft).unwrap().tasks[0];
        let part = |key: &str| GraphPart {
            key: key.into(),
            title: key.into(),
            description: "Half".into(),
            depends_on: Vec::new(),
        };
        let edits = [Edit::SplitTask {
            task: Reference::Id(task.0),
            into: vec![part("one"), part("two")],
        }];
        let change = Change {
            project,
            base: store.graph(project).unwrap().0,
            edits: &edits,
            reason: "x",
            author: Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
        let part = store.graph(project).unwrap().1.tasks.last().unwrap().id;
        let never = ApproachSetting::Never;
        worker.id = store.assign(project, part, never, None).unwrap();

        let [same, new] = worker.prompts();
        assert!(!same.contains("Decisions about"), "{same}");
        let places = [
            "Half",
            "# Decisions about the idea \"Trains\"",
            "The user decided this.",
            "- Only fast ones",
            "An agent decided this",
            "- SQLite",
        ]
        .map(|text| {
            assert_eq!(new.matches(text).count(), 1, "{text}: {new}");
            new.find(text).unwrap()
        });
        assert!(places.is_sorted(), "{new}");
    }

    #[test]
    fn a_session_with_a_new_task_is_told_everything_until_it_knows_it() {
        let mut worker = Worker::new();
        let introduction = || Some(reuse::introduction(&["src/new".into()]));
        let told = |job: &Job, introduction| {
            prompt(
                job,
                introduction,
                &job.assignment.prompt,
                &["make test".into()],
                &[],
            )
        };
        let first = worker.run(true, &RunEnd::Crashed, None);
        let again = worker.run(true, &RunEnd::Interrupted, None);
        for job in [&first, &again] {
            let told = told(job, introduction());
            let begin = told.find("Your earlier task is finished").unwrap();
            let files = told.find("- src/new\n").unwrap();
            let task = told.find("The new task:\n\nTitle\n\nText\n\n").unwrap();
            assert!(begin == 0 && files < task, "{told}");
            assert!(told.contains("make test"), "{told}");
            assert!(told.ends_with("arrives as the next message."), "{told}");
        }
        let later = told(&again, None);
        assert!(
            !later.contains("Text") && !later.contains("earlier task"),
            "{later}"
        );
        let lost = worker.run(false, &RunEnd::Interrupted, None);
        assert!(told(&lost, None).starts_with("Title\n\nText\n\n"));
    }

    #[test]
    fn a_lost_session_hears_nothing_about_the_earlier_task() {
        let mut worker = Worker::new();
        let always = ApproachSetting::Always;
        let state = &mut worker.state;
        let work = state.store.assignment(worker.id).unwrap();
        let task = work.tasks[0].id;
        let settings = reuse::settings(&state.agent(work.project, Role::Worker, None).unwrap());
        let job = worker.run(true, &RunEnd::Submitted, None);
        let store = &mut worker.state.store;
        store
            .set_run_session(job.context.run, Some("session"))
            .unwrap();
        let mut counted = crate::tokens::Counted::default();
        counted.largest_context = Some(1);
        store.set_tokens(job.context.run, &counted).unwrap();
        let edits = serde_json::json!([{
            "edit": "add_task", "key": "next", "title": "Next", "description": "More",
            "depends_on": [task],
        }]);
        let edits: Vec<_> = serde_json::from_value(edits).unwrap();
        let change = crate::store::Change {
            project: work.project,
            base: 1,
            edits: &edits,
            reason: "",
            author: choreographer_core::graph::Author::User,
            run: None,
            causes: &[],
        };
        store.change(&change).unwrap();
        let next = choreographer_core::graph::TaskId(task.0 + 1);
        worker.id = (store.assign(work.project, next, always, Some(&settings))).unwrap();

        let id = worker.id;
        let project = store.project(work.project).unwrap();
        let assignment = store.assignment(id).unwrap();
        let mut job = (worker.state)
            .job(&worker.paths, project, assignment, Some(1))
            .unwrap();
        let history = worker.state.store.history(work.project, 1).unwrap();
        let expected = "Task 2: Started, and goes on with what the worker of #1 learned";
        assert_eq!(history[0].message, expected);
        let server = Server {
            state: std::sync::Arc::new(std::sync::Mutex::new(worker.state)),
            paths: std::sync::Arc::new(worker.paths),
            stop: std::sync::mpsc::channel().0,
        };
        assert!(server.introduction(&job).unwrap().is_some());

        // The provider does not know the session, so a new one starts, and crashes at once.
        let owner = Owner::Assignment(id);
        for session in [None, Some("new")] {
            let provider = crate::config::Provider::Claude;
            let mut state = server.state();
            state.store.set_session(owner, provider, session).unwrap();
            job.assignment = state.store.assignment(id).unwrap();
            drop(state);
            assert_eq!(job.assignment.session.as_deref(), session);
            assert_eq!(server.introduction(&job).unwrap(), None);
        }
    }

    #[test]
    fn a_worker_is_told_which_files_other_work_has_changed() {
        assert_eq!(approach::merged_since(&[]), None);
        let files: Vec<_> = (1..=52).map(|number| format!("f{number}")).collect();
        let told = approach::merged_since(&files).unwrap();
        assert!(
            told.contains("- f1\n") && told.contains("- f50\n- and 2 more"),
            "{told}"
        );
        assert!(told.contains("submit_approach again"), "{told}");
    }
}
