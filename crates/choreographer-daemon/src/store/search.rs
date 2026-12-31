//! Finding what was written in a project. `search.sql` has the index, and says how it stays
//! complete.

use super::Store;
use super::planner::read_message;
use super::settled::Source;
use crate::{Error, Result};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::ChatMessage;
use choreographer_core::search::{Around, Hit, Kind, Whole, named_task};
use rusqlite::{OptionalExtension, params};
use std::ops::Range;

/// How many results there are of each kind.
const PER_KIND: usize = 5;
/// Up to so many matches are ranked.
const RANKED: i64 = 5000;
/// The words of a passage. SQLite allows at most 64.
const WORDS: usize = 48;
/// How many messages are shown before and after one that was found.
const BEFORE: usize = 20;
const AFTER: usize = 80;
/// Around the words that match. Nobody types these characters.
const START: char = '\u{2}';
const END: char = '\u{3}';

/// The number of a source in the view `searchable`. Messages have one more.
fn source(kind: Kind) -> i64 {
    match kind {
        Kind::Conversation => 1,
        Kind::Instructions => 3,
        Kind::Questions => 4,
        Kind::Reviews => 5,
        Kind::Summaries => 6,
        Kind::Log => 7,
    }
}

impl Store {
    /// The texts of a project that have words with all these beginnings: the best of each kind,
    /// grouped by kind.
    pub fn search(&self, project: ProjectId, text: &str) -> Result<Vec<Hit>> {
        let Some(query) = query(text) else {
            return Ok(Vec::new());
        };
        let best = self.best(project, &query)?;
        let mut hits = Vec::new();
        for kind in Kind::ALL {
            let first = source(kind) as usize;
            let mut keys = best[first].clone();
            if kind == Kind::Conversation {
                // What somebody said matters more than reports about work.
                keys.extend(&best[first + 1]);
                keys.truncate(PER_KIND);
            }
            for key in keys {
                hits.push(self.hit(&query, kind, key)?);
            }
        }
        Ok(hits)
    }

    /// The entries that match, by their source: the best first, and among equals the newest. If a
    /// word is in very many texts, only the newest are worth anything, and ranking all of them
    /// would take longer than the user needs for the next key.
    fn best(&self, project: ProjectId, query: &str) -> Result<[Vec<i64>; 8]> {
        const FOUND: &str = "FROM search WHERE search MATCH ?1 AND rowid >= ?2 AND rowid < ?3";
        let mut best: [Vec<i64>; 8] = Default::default();
        let (start, end) = (project.0 << 44, (project.0 + 1) << 44);
        let sql = format!("SELECT count(*) FROM (SELECT 1 {FOUND} LIMIT ?4)");
        let mut count = self.db.prepare_cached(&sql)?;
        let count: i64 = count.query_row(params![query, start, end, RANKED], |row| row.get(0))?;
        if count < RANKED {
            let sql = format!("SELECT rowid {FOUND} ORDER BY bm25(search), rowid DESC");
            let mut ranked = self.db.prepare_cached(&sql)?;
            let mut rows = ranked.query(params![query, start, end])?;
            while let Some(row) = rows.next()? {
                let key: i64 = row.get(0)?;
                let list = &mut best[(key >> 40 & 7) as usize];
                if list.len() < PER_KIND {
                    list.push(key);
                }
            }
            return Ok(best);
        }
        let sql = format!("SELECT rowid {FOUND} ORDER BY rowid DESC LIMIT ?4");
        let mut newest = self.db.prepare_cached(&sql)?;
        for (source, list) in (0..).zip(&mut best) {
            let start = start | source << 40;
            let values = params![query, start, start + (1 << 40), PER_KIND as i64];
            let rows = newest.query_map(values, |row| row.get(0))?;
            *list = rows.collect::<rusqlite::Result<_>>()?;
        }
        Ok(best)
    }

    fn hit(&self, query: &str, kind: Kind, key: i64) -> Result<Hit> {
        let mut passage = self.db.prepare_cached(
            "SELECT snippet(search, 0, ?3, ?4, '\u{2026}', ?5) FROM search
             WHERE search MATCH ?1 AND rowid = ?2",
        )?;
        let values = params![query, key, START.to_string(), END.to_string(), WORDS as i64];
        let found: String = passage.query_row(values, |row| row.get(0))?;
        let (passage, marks) = marked(&found);
        let (source, id) = (key >> 40 & 7, key & ((1 << 40) - 1));
        let mut about = self.db.prepare_cached(
            "SELECT task_id, assignment_id, at, CASE source WHEN 7 THEN text END FROM searchable
             WHERE source = ?1 AND id = ?2",
        )?;
        let hit = about.query_row([source, id], |row| {
            let message: Option<String> = row.get(3)?;
            let task: Option<i64> = row.get(0)?;
            let named = message.and_then(|message| named_task(&message));
            Ok(Hit {
                kind,
                id,
                task: task.map(TaskId).or(named),
                assignment: row.get::<_, Option<i64>>(1)?.map(AssignmentId),
                at: row.get(2)?,
                passage,
                marks,
            })
        })?;
        Ok(hit)
    }

    /// The whole text of a hit that is no message.
    pub fn found(&self, project: ProjectId, kind: Kind, id: i64) -> Result<Whole> {
        let sql = "SELECT at, text FROM searchable
                   WHERE source = ?1 AND id = ?2 AND project_id = ?3";
        let values = params![source(kind), id, project.0];
        let found = self.db.query_row(sql, values, |row| {
            Ok(Whole {
                kind,
                id,
                at: row.get(0)?,
                text: row.get(1)?,
            })
        });
        found.optional()?.ok_or_else(gone)
    }

    /// A message of the conversation with those around it.
    pub fn chat_around(&self, project: ProjectId, id: i64) -> Result<Around> {
        let read = |sql: &str, limit: usize| -> Result<Vec<ChatMessage>> {
            let mut query = self.db.prepare(sql)?;
            let rows = query.query_map(params![project.0, id, limit as i64], read_message)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let mut messages = read(
            "SELECT * FROM messages WHERE project_id = ?1 AND id <= ?2 ORDER BY id DESC LIMIT ?3",
            BEFORE + 1,
        )?;
        if messages.first().is_none_or(|message| message.id != id) {
            return Err(gone());
        }
        messages.reverse();
        let mut after = read(
            "SELECT * FROM messages WHERE project_id = ?1 AND id > ?2 ORDER BY id LIMIT ?3",
            AFTER + 1,
        )?;
        let next = after.get(AFTER).map(|message| message.id);
        after.truncate(AFTER);
        messages.extend(after);
        self.name_answers(&mut messages, Source::Planner)?;
        Ok(Around { id, messages, next })
    }
}

fn gone() -> Error {
    Error("this text does not exist any more".into())
}

/// Turns what the user typed into a query for the beginnings of words. In quotes nothing has a
/// meaning for FTS5. Nothing is left of a text without letters and digits.
fn query(text: &str) -> Option<String> {
    let is_accent = |character| ('\u{300}'..='\u{36f}').contains(&character);
    let words = text.split(|one: char| !one.is_alphanumeric() && !is_accent(one));
    let words = words.filter(|word| word.contains(char::is_alphanumeric));
    let words: Vec<_> = words.map(|word| format!("\"{word}\"*")).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Brings a passage into one line, and finds the words that match.
fn marked(found: &str) -> (String, Vec<Range<usize>>) {
    let mut passage = String::with_capacity(found.len());
    let (mut marks, mut start) = (Vec::new(), None);
    for character in found.chars() {
        match character {
            START => start = Some(passage.len()),
            END => marks.extend(start.take().map(|start| start..passage.len())),
            _ if character.is_whitespace() || character.is_control() => {
                if !passage.is_empty() && !passage.ends_with(' ') {
                    passage.push(' ');
                }
            }
            _ => passage.push(character),
        }
    }
    passage.truncate(passage.trim_end().len());
    (passage, marks)
}

#[cfg(test)]
mod tests;
