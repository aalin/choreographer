//! How the project's own checks went for work.

use super::{Answer, Files, Now, Work};
use crate::runs::{CHECK_LINES, check_log};
use crate::server::Server;
use crate::store::{RunId, StoredProject};
use crate::{Result, text, worktree};
use choreographer_core::assignment::{AssignmentId, Check};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// How many bytes are read from the end of the output of a check.
const OUTPUT: u64 = 2_000_000;

/// The results of the latest time that the checks ran.
struct Latest<'a> {
    checks: &'a [Check],
    /// The work that they are about.
    commit: &'a str,
    /// They ran on the work together with this integrated commit.
    together: Option<&'a str>,
}

impl Server {
    pub(super) fn read_checks(&self, project: &StoredProject, id: AssignmentId) -> Result<Answer> {
        let work = self.state().work(project, id)?;
        // What is said about the checks is also of use without the files.
        let (now, mut head) = match &work.now {
            Now::At(source) => {
                let now = self.files_of(project, id, source.clone())?;
                let version = work.version(&source.base, now.commit.as_deref());
                (Some(now), format!("{}\nVersion: {version}\n", work.name()))
            }
            Now::Moving => (
                None,
                format!(
                    "{}\nVersion: its files are being prepared or saved at this moment\n",
                    work.name()
                ),
            ),
            Now::Nothing => (None, format!("{}\nIt has changed no files.\n", work.name())),
        };
        head.push_str(&self.checks_in_short(project, &work, now.as_ref())?);
        let Some(latest) = latest(project, &work)? else {
            let body = String::new();
            return Ok(Answer { head, body });
        };

        let results = latest.checks.iter().map(|check| {
            let result = if check.passed { "passed" } else { "failed" };
            format!("{result}: {}", text::clean(&check.command))
        });
        let mut parts = vec![results.collect::<Vec<_>>().join("\n")];
        let runs = self.state().store.runs(id)?;
        let mut whole = Vec::new();
        for (index, check) in latest.checks.iter().enumerate() {
            if check.passed {
                continue;
            }
            let command = text::clean(&check.command);
            let output = match check.output.trim() {
                "" => "It has printed nothing.",
                _ => &check.output,
            };
            if check.output.split('\n').count() < CHECK_LINES {
                parts.push(format!("--- Output of {command}\n{output}"));
                continue;
            }
            parts.push(format!(
                "--- The last {CHECK_LINES} lines of the output of {command}\n{output}"
            ));
            whole.push(match self.whole_output(&runs, index, check) {
                Some(output) => format!("--- All of the output of {command}\n{output}"),
                None => format!("--- The rest of the output of {command} is not kept any more."),
            });
        }
        parts.append(&mut whole);
        Ok(Answer {
            head,
            body: parts.join("\n\n"),
        })
    }

    /// Everything that a check has printed. The results do not say from which run they are, so
    /// this finds the one whose output ends in the same way.
    fn whole_output(&self, runs: &[RunId], index: usize, check: &Check) -> Option<String> {
        runs.iter().find_map(|run| {
            let directory = self.paths.runs().join(run.0.to_string());
            let output = read_end(&directory.join(check_log(index))).ok()?;
            output.ends_with(&check.output).then_some(output)
        })
    }

    /// Whether the checks passed, and whether that is about the changes as they are now. In lines
    /// that end with a period.
    pub(super) fn checks_in_short(
        &self,
        project: &StoredProject,
        work: &Work,
        now: Option<&Files>,
    ) -> Result<String> {
        let mut lines = Vec::new();
        lines.extend(work.checking.map(str::to_owned));
        let Some(latest) = latest(project, work)? else {
            lines.push(work.no_checks().into());
            return Ok(lines.join("\n"));
        };
        let passed = latest.checks.iter().filter(|check| check.passed).count();
        let mut line = format!(
            "Checks: {passed} of {} passed, for commit {}",
            latest.checks.len(),
            latest.commit
        );
        if let Some(integrated) = latest.together {
            line += &format!(" together with the merged work up to commit {integrated}");
        }
        line.push('.');
        lines.push(line);
        let is_same = match now {
            Some(now) => {
                let checked = worktree::tree(&project.path, latest.commit)?;
                Some(checked == now.snapshots.name(&now.files))
            }
            None => None,
        };
        lines.push(
            match is_same {
                Some(true) => "They belong to the changes as they are now.",
                Some(false) => "The work has changed since, so they do not belong to it as it is now.",
                None => "Whether they belong to the changes as they are now is not known at this moment.",
            }
            .into(),
        );
        Ok(lines.join("\n"))
    }
}

fn latest<'a>(project: &StoredProject, work: &'a Work) -> Result<Option<Latest<'a>>> {
    let stored = &work.stored;
    let Some(commit) = stored.commit.as_deref() else {
        return Ok(None);
    };
    let compared = stored.compared.as_ref();
    if let Some(compared) = compared
        && let Some(checks) = compared.checks.as_deref().filter(|c| !c.is_empty())
    {
        let is_alone = compared.tree == Some(worktree::tree(&project.path, commit)?);
        return Ok(Some(Latest {
            checks,
            commit,
            together: (!is_alone).then_some(&compared.integrated),
        }));
    }
    let checks = &*stored.checks;
    Ok((!checks.is_empty()).then_some(Latest {
        checks,
        commit,
        together: None,
    }))
}

/// Reads the output of a check in the way in which its end was kept.
fn read_end(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let left_out = size.saturating_sub(OUTPUT);
    file.seek(SeekFrom::Start(left_out))?;
    let mut bytes = Vec::new();
    file.take(OUTPUT).read_to_end(&mut bytes)?;
    let output = String::from_utf8_lossy(&bytes);
    let lines = output.strip_suffix('\n').unwrap_or(&output).split('\n');
    let mut lines: Vec<_> = lines.map(text::clean).collect();
    if left_out > 0 {
        // The first line has lost its beginning.
        lines[0] = format!("(the first {left_out} bytes are left out)");
    }
    Ok(lines.join("\n"))
}
