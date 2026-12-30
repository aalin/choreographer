//! The changed files of a diff, and the functions and types in which their lines changed.
//!
//! It only says what is certain: something that was moved or renamed is one entry that was removed
//! and one that was added.

use super::{Kind, Reviewing, Row, parse};
use choreographer_core::assignment::FileVersions;
use choreographer_core::diff;
use choreographer_core::text::is_unsafe;
use choreographer_syntax::{Definition, DefinitionKind, Language, definitions};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

/// Longer names are cut.
const MAX_NAME: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Change {
    File,
    Added,
    Changed,
    Removed,
}

/// A line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub change: Change,
    pub name: String,
    pub added: usize,
    pub removed: usize,
    /// The row of the file, or of the first changed line.
    pub row: usize,
    /// How many comments of the user a file has.
    pub comments: usize,
}

/// A function or type, in the versions in which it exists.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    name: String,
    is_function: bool,
    change: Change,
    added: usize,
    removed: usize,
    /// The first changed row.
    row: Option<usize>,
    /// Empty lines around a new method do not change the type, so it is not listed for them.
    matters: bool,
}

/// What the lines of a diff belong to. All rows are counted from the first file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    items: Vec<Item>,
    /// The item of each row.
    rows: Vec<Option<usize>>,
}

impl Outline {
    /// Parses the files, which takes a moment.
    pub fn new(diff: &str, files: &[FileVersions]) -> Self {
        let rows = parse(diff);
        let mut outline = Self {
            items: Vec::new(),
            rows: vec![None; rows.len()],
        };
        for section in sections(&rows) {
            let name = &rows[section.start].text;
            let versions = files.iter().find(|file| file.path == *name);
            let language = language(&rows, &section);
            if let Some((versions, language)) = versions.zip(language) {
                outline.add_file(&rows, section, versions, language);
            }
        }
        outline
    }

    /// Adds nothing if a version cannot be parsed.
    fn add_file(
        &mut self,
        rows: &[Row],
        section: Range<usize>,
        versions: &FileVersions,
        language: Language,
    ) -> Option<()> {
        let changed = &rows[section.clone()];
        let new = versions.new.as_deref().unwrap_or_default();
        // The diff says exactly what was there before.
        let old = match &versions.old {
            Some(old) => old.clone(),
            None => before(changed, new)?,
        };
        // Git's own result of a merge can have conflicts, which are no code.
        let is_known =
            versions.old.is_some() || !old.lines().any(|line| line.starts_with("<<<<<<< "));
        let new_definitions = definitions(language, new)?;
        let old_definitions = match is_known {
            true => definitions(language, &old)?,
            false => Vec::new(),
        };
        let first = self.items.len();
        let pairs = pairs(&old_definitions, &new_definitions, changed);
        let names = Names::new(&old_definitions, &new_definitions);
        let mut of_old = HashMap::new();
        for (index, definition) in new_definitions.iter().enumerate() {
            let old = pairs.get(&index).copied();
            of_old.extend(old.map(|old| (old, first + index)));
            let change = match old {
                None if is_known => Change::Added,
                _ => Change::Changed,
            };
            let name = names.name(definition, false);
            self.items.push(Item::new(definition, name, change));
        }
        for (index, definition) in old_definitions.iter().enumerate() {
            of_old.entry(index).or_insert_with(|| {
                let name = names.name(definition, true);
                self.items
                    .push(Item::new(definition, name, Change::Removed));
                self.items.len() - 1
            });
        }
        let old_lines = innermost(&old_definitions);
        let new_lines = innermost(&new_definitions);
        for index in section {
            let row = &rows[index];
            let at = |lines: &[Option<usize>]| lines.get(row.number?).copied().flatten();
            let item = match row.kind {
                Kind::Removed => at(&old_lines).map(|old| of_old[&old]),
                Kind::Added | Kind::Context => at(&new_lines).map(|new| first + new),
                _ => None,
            };
            self.rows[index] = item;
            let Some(item) = item.map(|item| &mut self.items[item]) else {
                continue;
            };
            match row.kind {
                Kind::Added => item.added += 1,
                Kind::Removed => item.removed += 1,
                _ => continue,
            }
            item.row.get_or_insert(index);
            item.matters |= item.is_function || !row.text.trim().is_empty();
        }
        Some(())
    }
}

impl Item {
    fn new(definition: &Definition, name: String, change: Change) -> Self {
        Self {
            name,
            is_function: definition.kind == DefinitionKind::Function,
            change,
            added: 0,
            removed: 0,
            row: None,
            matters: false,
        }
    }
}

/// The rows of each file. The first one has its name.
fn sections(rows: &[Row]) -> impl Iterator<Item = Range<usize>> {
    let is_file = |(index, row): (usize, &Row)| (row.kind == Kind::File).then_some(index);
    let starts: Vec<_> = rows.iter().enumerate().filter_map(is_file).collect();
    let ends: Vec<_> = starts.iter().skip(1).copied().collect();
    let ends = ends.into_iter().chain([rows.len()]);
    starts.into_iter().zip(ends).map(|(start, end)| start..end)
}

/// The language of a file, if its functions can be found.
fn language(rows: &[Row], section: &Range<usize>) -> Option<Language> {
    // The new version comes after the old one.
    let mut lines = rows[section.clone()].iter().rev();
    let first = lines.find(|row| row.number == Some(1));
    let name = &rows[section.start].text;
    let language = Language::from_file(name, first.map(|row| &*row.text))?;
    language.has_definitions().then_some(language)
}

/// The file before the change, from the diff and the file after it. Nothing if they do not belong
/// together.
fn before(changed: &[Row], new: &str) -> Option<String> {
    let new: Vec<_> = new.lines().collect();
    let mut old = Vec::new();
    // How many lines of the new version are used.
    let mut used = 0;
    for row in changed {
        match row.kind {
            Kind::Removed => old.push(&*row.text),
            Kind::Added | Kind::Context => {
                let line = row.number?.checked_sub(1)?;
                old.extend(new.get(used..line)?);
                // The end of the whole diff has no spaces.
                if new.get(line)?.trim_end() != row.text.trim_end() {
                    return None;
                }
                if row.kind == Kind::Context {
                    old.push(&*row.text);
                }
                used = line + 1;
            }
            Kind::Hunk => {
                // Lines can be removed without any other line around them.
                let (_, range) = row.text.split_once(" +")?;
                let range = diff::range(range.split(' ').next());
                let line = range.start.saturating_sub(usize::from(!range.is_empty()));
                old.extend(new.get(used..line)?);
                used = line;
            }
            _ => {}
        }
    }
    old.extend(new.get(used..)?);
    Some(old.join("\n"))
}

type Key<'a> = (DefinitionKind, &'a str, Option<&'a str>);

fn key(definition: &Definition) -> Key<'_> {
    let detail = definition.detail.as_deref();
    (definition.kind, &definition.name, detail)
}

/// Finds the old version of each new definition, by its number.
fn pairs(old: &[Definition], new: &[Definition], changed: &[Row]) -> HashMap<usize, usize> {
    let mut same: HashMap<Key<'_>, [Vec<usize>; 2]> = HashMap::new();
    for (version, definitions) in [old, new].into_iter().enumerate() {
        for (index, definition) in definitions.iter().enumerate() {
            same.entry(key(definition)).or_default()[version].push(index);
        }
    }
    let unchanged = Unchanged::new(changed);
    let mut pairs = HashMap::new();
    for [mut before, mut after] in same.into_values() {
        if before.len().max(after.len()) > 1 {
            // Those that begin with the same line are the same.
            let mut lines: HashMap<_, _> = after.iter().map(|at| (new[*at].line, *at)).collect();
            before.retain(|at| {
                let line = unchanged.new_line(old[*at].line);
                let found = line.and_then(|line| lines.remove(&line));
                pairs.extend(found.map(|found| (found, *at)));
                found.is_none()
            });
            after.retain(|at| !pairs.contains_key(at));
        }
        // Of several others, nobody knows which is which.
        if let ([before], [after]) = (&before[..], &after[..]) {
            pairs.insert(*after, *before);
        }
    }
    pairs
}

/// Finds lines of the old version in the new one.
struct Unchanged {
    /// The new line for each one that the diff shows, or nothing if it was removed.
    shown: BTreeMap<usize, Option<usize>>,
}

impl Unchanged {
    fn new(changed: &[Row]) -> Self {
        let mut shown = BTreeMap::new();
        let mut old = 0;
        for row in changed {
            match (row.kind, row.number) {
                (Kind::Hunk, _) => {
                    let mut ranges = row.text.split(' ').skip(1);
                    let [before, after] = [(); 2].map(|()| diff::range(ranges.next()));
                    // An empty range names the line before it.
                    let next = |range: &Range<usize>| range.start + usize::from(range.is_empty());
                    old = next(&before);
                    // What is above has the same distance as the start.
                    let above = next(&after).checked_sub(1);
                    if let Some(line) = old.checked_sub(1) {
                        shown.entry(line).or_insert(above);
                    }
                }
                (Kind::Removed, _) => {
                    shown.insert(old, None);
                    old += 1;
                }
                (Kind::Context, Some(new)) => {
                    shown.insert(old, Some(new));
                    old += 1;
                }
                (Kind::Added, Some(new)) => {
                    // The next line that is not in the diff comes after it.
                    shown.insert(old, Some(new + 1));
                }
                _ => {}
            }
        }
        Self { shown }
    }

    fn new_line(&self, old: usize) -> Option<usize> {
        if let Some(line) = self.shown.get(&old) {
            return *line;
        }
        // The next place that the diff shows is below, or it is after the last one.
        let below = self
            .shown
            .range(old..)
            .find_map(|(at, new)| Some((*at, (*new)?)));
        if let Some((at, new)) = below {
            return new.checked_sub(at - old);
        }
        let above = self.shown.range(..old).next_back();
        above.map_or(Some(old), |(at, new)| Some((*new)? + old - at))
    }
}

/// Which definitions have the same name in a file, so that more has to be said.
struct Names<'a> {
    /// The details for each name in both versions.
    details: HashMap<&'a str, Vec<Option<&'a str>>>,
    /// How often each name with its detail is in the old and the new version.
    counts: [HashMap<(&'a str, Option<&'a str>), usize>; 2],
}

impl<'a> Names<'a> {
    fn new(old: &'a [Definition], new: &'a [Definition]) -> Self {
        let mut names = Self {
            details: HashMap::new(),
            counts: Default::default(),
        };
        for (version, definitions) in [old, new].into_iter().enumerate() {
            for one in definitions {
                let detail = one.detail.as_deref();
                let count = names.counts[version].entry((&one.name, detail));
                let count = count.or_default();
                *count += 1;
                if *count == 1 {
                    let details = names.details.entry(&one.name).or_default();
                    if !details.contains(&detail) {
                        details.push(detail);
                    }
                }
            }
        }
        names
    }

    fn name(&self, one: &Definition, is_old: bool) -> String {
        let detail = one.detail.as_deref();
        let mut more = Vec::new();
        if self.details[&*one.name].len() > 1 {
            more.extend(detail.map(str::to_owned));
        }
        let count = |version: usize| self.counts[version].get(&(&*one.name, detail)).copied();
        if count(0).max(count(1)) > Some(1) {
            let which = if is_old { "old line" } else { "line" };
            more.push(format!("{which} {}", one.line));
        }
        let name = match more.is_empty() {
            true => one.name.clone(),
            false => format!("{} ({})", one.name, more.join(", ")),
        };
        let name = name.chars().take(MAX_NAME);
        name.map(|c| if is_unsafe(c) { ' ' } else { c }).collect()
    }
}

/// The innermost definition at each line. The first line has the number 1.
fn innermost(definitions: &[Definition]) -> Vec<Option<usize>> {
    let last = definitions.iter().map(|one| one.last).max().unwrap_or(0);
    let mut order: Vec<_> = (0..definitions.len()).collect();
    order.sort_by_key(|index| definitions[*index].first);
    let mut next = order.into_iter().peekable();
    let mut open: Vec<usize> = Vec::new();
    let mut lines = vec![None];
    for line in 1..=last {
        while let Some(index) = next.next_if(|index| definitions[*index].first <= line) {
            open.push(index);
        }
        while open
            .pop_if(|index| definitions[*index].last < line)
            .is_some()
        {}
        lines.push(open.last().copied());
    }
    lines
}

impl Reviewing {
    /// The changed files whose functions can be found.
    pub fn files_with_functions(&self) -> Vec<String> {
        let sections = sections(&self.rows);
        let known = sections.filter(|section| language(&self.rows, section).is_some());
        known
            .map(|section| self.rows[section.start].text.clone())
            .collect()
    }

    /// Takes over what [`Outline::new`] has found, if it is about the same diff.
    pub fn set_outline(&mut self, outline: Outline) {
        if outline.rows.len() == self.rows.len() - self.first_file() {
            self.outline = Some(outline);
        }
    }

    fn first_file(&self) -> usize {
        let mut rows = self.rows.iter();
        let first = rows.position(|row| row.kind == Kind::File);
        first.unwrap_or(self.rows.len())
    }

    fn item(&self, row: usize) -> Option<&Item> {
        let outline = self.outline.as_ref()?;
        let at = row.checked_sub(self.first_file())?;
        let item = outline.rows.get(at).copied().flatten()?;
        outline.items.get(item)
    }

    /// The function or type at a row, if it is known.
    pub fn function(&self, row: usize) -> Option<&str> {
        self.item(row).map(|item| &*item.name)
    }

    /// The files, and below each one what changed in it, in the order of the diff.
    pub fn entries(&self) -> Vec<Entry> {
        let start = self.first_file();
        let items = self.outline.iter().flat_map(|outline| &outline.items);
        let items = items.filter_map(|item| {
            let row = start + item.row.filter(|_| item.matters)?;
            Some(Entry {
                change: item.change,
                name: item.name.clone(),
                added: item.added,
                removed: item.removed,
                row,
                comments: 0,
            })
        });
        let files = sections(&self.rows).map(|section| {
            let rows = &self.rows[section.clone()];
            let count = |kind| rows.iter().filter(|row| row.kind == kind).count();
            Entry {
                change: Change::File,
                name: rows[0].text.clone(),
                added: count(Kind::Added),
                removed: count(Kind::Removed),
                row: section.start,
                comments: self.comments.range(section).count(),
            }
        });
        let mut entries: Vec<_> = items.chain(files).collect();
        entries.sort_by_key(|entry| entry.row);
        entries
    }

    /// The entry in which a row is. Before the first file, that is the first one.
    pub fn entry_at(&self, entries: &[Entry], row: usize) -> usize {
        let first = self.item(row).and_then(|item| item.row);
        let first = first.map(|first| first + self.first_file());
        let mut known = entries.iter();
        let exact = first.and_then(|first| known.position(|entry| entry.row == first));
        exact.unwrap_or_else(|| {
            let is_file = |entry: &Entry| entry.change == Change::File && entry.row <= row;
            entries.iter().rposition(is_file).unwrap_or(0)
        })
    }
}

#[cfg(test)]
pub mod tests;
