//! What has happened in a project, and waiting for what happens next. A wait has a thread of its
//! own and gives the state's lock back while nothing happens, so nobody waits for it.

use super::asked::{name_of, state_of};
use super::overview::cannot_start;
use super::{TITLE, short};
use crate::planner::date;
use crate::server::{Server, State};
use crate::store::{
    Asked, AskedFilter, DraftChange, EventFilter, Happened, StoredAssignment, StoredProject,
};
use crate::{Error, Result, text};
use choreographer_core::asked::{AskedId, Origin, StateFilter};
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState};
use choreographer_core::events::{Cursor, EventKind, MAX_WAIT, WAIT};
use choreographer_core::known::Known;
use choreographer_core::protocol::{Reply, ServerMessage, WaitCall};
use choreographer_core::state;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

impl Server {
    /// Answers the request when the wait is over. The connection can be used meanwhile, and the
    /// wait ends with it.
    pub(crate) fn begin_wait(&self, connection: u64, request: u64, path: PathBuf, call: WaitCall) {
        let server = self.clone();
        thread::spawn(move || {
            let result = server.wait_for_events(connection, &path, call);
            let result = match result {
                Ok(text) => Reply::Text { text },
                Err(Error(message)) => Reply::Error { message },
            };
            let answer = ServerMessage::Response {
                id: request,
                result,
            };
            server.state().send(connection, answer);
        });
    }

    pub(super) fn wait_for_events(
        &self,
        connection: u64,
        path: &Path,
        call: WaitCall,
    ) -> Result<String> {
        let seconds = call.seconds.unwrap_or(WAIT);
        if seconds > MAX_WAIT {
            return Err(Error(format!(
                "seconds can be at most {MAX_WAIT}. Wait again with the new cursor to go on"
            )));
        }
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let project = self.found(path)?;
        let is_default = call.kinds.is_empty();
        let wanted = EventFilter {
            kinds: match is_default {
                true => EventKind::RELEVANT.to_vec(),
                false => call.kinds,
            },
            task: call.task,
            idea: call.idea,
        };
        let mut state = self.state();
        let arrived = state.store.arrived();
        let begin = match call.cursor {
            Some(cursor) => state.position(&project, cursor)?,
            None => state.store.last_event(project.id)?,
        };
        let (mut last, mut left_out) = (begin, 0);
        loop {
            let page = state.store.events_after(project.id, last, &wanted)?;
            last = page.last;
            left_out += page.left_out;
            let left = deadline.saturating_duration_since(Instant::now());
            let mut head = if !page.events.is_empty() {
                "This has happened, the oldest first.".to_owned()
            } else if left.is_zero() {
                format!("Nothing that you wait for has happened within {seconds} seconds.")
            } else if !state.is_connected(connection) {
                return Err(Error("the one who waited is gone".into()));
            } else {
                let woken = arrived.wait_timeout(state, left);
                state = woken.expect("a command handler panicked").0;
                continue;
            };
            if left_out > 0 {
                let from = cursor(&project, begin);
                head += &format!(
                    " {left_out} other events did not end the wait. To see them, call read_events \
                     with cursor: {from}"
                );
            }
            return state.events_text(&project, head, &page.events, last, page.has_more);
        }
    }
}

impl State {
    pub(super) fn read_events(
        &mut self,
        project: &StoredProject,
        from: Option<Cursor>,
        mut wanted: EventFilter,
    ) -> Result<String> {
        if wanted.kinds.is_empty() {
            wanted.kinds = EventKind::ALL.to_vec();
        }
        let begin = match from {
            Some(cursor) => self.position(project, cursor)?,
            None => self.store.before_newest(project.id, &wanted)?,
        };
        let page = self.store.events_after(project.id, begin, &wanted)?;
        let mut head = match (page.events.is_empty(), from) {
            (false, _) => "This has happened, the oldest first.".to_owned(),
            (true, Some(_)) => "Nothing that fits has happened since this cursor.".into(),
            (true, None) => "Nothing that fits has happened yet.".into(),
        };
        if from.is_none() {
            head += &format!(
                " Without a cursor, these are only the newest events. To read from the first one \
                 that was recorded, call it again with cursor: {}",
                cursor(project, 0)
            );
        }
        self.events_text(project, head, &page.events, page.last, page.has_more)
    }

    /// The number of the event that a cursor names, if it can be one of this project.
    fn position(&self, project: &StoredProject, cursor: Cursor) -> Result<i64> {
        let why = if cursor.project != project.id {
            "belongs to another project"
        } else if cursor.event > self.store.last_event(project.id)? {
            "is newer than everything that has happened"
        } else {
            return Ok(cursor.event);
        };
        Err(Error(format!(
            "the cursor {cursor} {why}. Use one from an answer of read_events or wait_for_events \
             for this project, or leave it out"
        )))
    }

    fn events_text(
        &mut self,
        project: &StoredProject,
        head: String,
        events: &[Happened],
        last: i64,
        has_more: bool,
    ) -> Result<String> {
        let mut parts = vec![head];
        let view = self.view(project)?;
        parts.extend(cannot_start(view.state).map(str::to_owned));

        let mut asked = HashMap::new();
        if events.iter().any(|event| event.asked.is_some()) {
            let wanted = AskedFilter {
                state: StateFilter::All,
                ..AskedFilter::default()
            };
            let all = self.store.asked_in(project.id, wanted)?;
            asked.extend(all.into_iter().map(|one| (one.id, one)));
        }
        let mut assignments = Vec::new();
        let plan = self.plan(project.id)?;
        if events.iter().any(|event| event.assignment.is_some()) {
            let all = self.store.assignments(project.id)?;
            assignments.extend(all);
        }
        let reviews: HashMap<_, _> = (assignments.iter())
            .filter_map(|work| Some((work.shown.id, for_review(work)?)))
            .collect();
        let assignments: Vec<_> = assignments.into_iter().map(|work| work.shown).collect();
        let known = Known {
            project: Some(&view),
            plan: &plan,
            assignments: &assignments,
        };
        let mut lines = Vec::new();
        let mut has_review = false;
        for event in events {
            if let Some(draft) = event.draft {
                lines.push(self.draft_line(project, event, draft)?);
                continue;
            }
            let work = event.assignment;
            let name = work.map(|id| self.store.settled_work(id)).transpose()?;
            let name = name.map(|work| name_of(&work));
            let asked = event.asked.and_then(|id| asked.get(&id));
            let mut line = line(event, name, asked, known);
            if event.kind == EventKind::Finished
                && let Some(review) = work.and_then(|id| reviews.get(&id))
            {
                line += review;
                has_review = true;
            }
            lines.push(line);
        }
        if !lines.is_empty() {
            parts.push(lines.join("\n"));
        }
        if events.iter().any(|event| event.draft.is_some()) {
            parts.push("To go on with a draft, read it with read_idea.".into());
        }
        if has_review {
            parts.push(
                "To review finished work, read its task with read_task, and then use read_changes, \
                 read_files and read_checks. With the permission of the user, decide_work approves \
                 this commit or requests changes, and recommend tells the user what you would \
                 decide."
                    .into(),
            );
        }
        let next = cursor(project, last);
        parts.push(match has_more {
            true => format!("[Cut: more has happened. To read on, use cursor: {next}]"),
            false => format!("To go on from here, use cursor: {next}"),
        });
        Ok(parts.join("\n\n"))
    }

    /// A new revision of a draft, with what became of it.
    fn draft_line(
        &self,
        project: &StoredProject,
        event: &Happened,
        draft: DraftChange,
    ) -> Result<String> {
        let DraftChange { idea, revision } = draft;
        let title = self.store.idea_summary(project.id, idea)?.title;
        let made = self.store.draft_revision(project.id, idea, revision)?;
        let newest = self.store.current_draft(project.id, idea)?;
        let what = match made.edits.is_empty() {
            true => format!("the draft was removed, which is revision {revision}"),
            false => format!("there is a new draft, revision {revision}"),
        };
        let now = match newest {
            Some(newest) if newest.number != revision => {
                format!(". Now: revision {} is the newest", newest.number)
            }
            _ if made.planned_at.is_some() => ". Now: it became tasks".into(),
            _ => String::new(),
        };
        Ok(format!(
            "- {} [{}] {what}. Idea {}: {}{now}",
            date(event.at),
            event.kind.as_str(),
            idea.0,
            text::clean(&short(&title, TITLE)),
        ))
    }
}

fn cursor(project: &StoredProject, event: i64) -> Cursor {
    Cursor {
        project: project.id,
        event,
    }
}

/// One event, with how it stands now, because that can be long ago.
fn line(event: &Happened, name: Option<String>, asked: Option<&Asked>, known: Known<'_>) -> String {
    let what = match event.kind {
        EventKind::Question => "waits for an answer",
        EventKind::Approach => "waits for a decision",
        EventKind::PassedOn => "was passed on to the user",
        EventKind::Settled => "does not wait any more",
        EventKind::Finished => "the work is finished",
        EventKind::Merged => "the work was merged",
        EventKind::Failed => "the work has failed",
        EventKind::Draft => unreachable!("it has a line of its own"),
    };
    let what = match event.asked {
        Some(id) => format!("{} {id} {what}", origin(id)),
        None => what.into(),
    };
    let mut text = format!("- {} [{}] {what}", date(event.at), event.kind.as_str());
    if let Some(name) = name {
        text += &format!(". {name}");
    }
    let now = match (asked, event.assignment) {
        (Some(asked), _) => {
            let by = asked.by.as_ref().map(|by| format!(" by {by}"));
            Some(format!("{}{}", state_of(asked), by.unwrap_or_default()))
        }
        (None, Some(id)) => work_now(known, id),
        (None, None) => None,
    };
    if let Some(now) = now {
        text += &format!(". Now: {now}");
    }
    text
}

/// The version of work that waits for a review, with its checks.
fn for_review(work: &StoredAssignment) -> Option<String> {
    let commit = work.commit.as_ref();
    let commit = commit.filter(|_| work.shown.state == AssignmentState::InReview)?;
    let passed = work.checks.iter().filter(|check| check.passed).count();
    let checks = match work.checks.len() {
        0 => "No checks ran".into(),
        all => format!("Checks: {passed} of {all} passed"),
    };
    let compared = work.compared.as_ref();
    let misfit = compared.and_then(|compared| compared.misfit());
    let misfit = misfit.map(|misfit| format!(" It does not fit the merged work: {misfit}."));
    Some(format!(
        ". Commit: {commit}. {checks}.{}",
        misfit.unwrap_or_default()
    ))
}

fn origin(id: AskedId) -> &'static str {
    match id.origin() {
        Origin::Worker | Origin::Planner | Origin::Idea => "the question",
        Origin::Approach => "the approach",
    }
}

fn work_now(known: Known<'_>, id: AssignmentId) -> Option<String> {
    let work: Option<&Assignment> = known.assignments.iter().find(|work| work.id == id);
    work.map(|work| short(&state::of_work(known, work).words(), TITLE))
}

#[cfg(test)]
mod tests;
