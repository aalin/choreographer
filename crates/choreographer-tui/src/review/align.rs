//! Finds the lines of a text again in a newer version of it.

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

/// How many pairs of lines are compared for one place.
const MAX_PAIRS: usize = 1_000_000;

/// The index in `new` of each line of `old` that is still there. The order never changes.
pub fn align<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<Option<usize>> {
    let mut found = vec![None; old.len()];
    // Places that are left. Each step makes them smaller.
    let mut places = vec![(0..old.len(), 0..new.len())];
    while let Some((mut a, mut b)) = places.pop() {
        while !a.is_empty() && !b.is_empty() && old[a.start] == new[b.start] {
            found[a.start] = Some(b.start);
            (a.start, b.start) = (a.start + 1, b.start + 1);
        }
        while !a.is_empty() && !b.is_empty() && old[a.end - 1] == new[b.end - 1] {
            (a.end, b.end) = (a.end - 1, b.end - 1);
            found[a.end] = Some(b.end);
        }
        if a.is_empty() || b.is_empty() {
            continue;
        }
        if a.len().saturating_mul(b.len()) <= MAX_PAIRS {
            longest(old, new, a, b, &mut found);
            continue;
        }
        // Lines that exist only once cannot be mistaken, and divide what is left.
        let (mut last_a, mut last_b) = (a.start, b.start);
        let mut parts = Vec::new();
        for (at, to) in unique(old, new, &a, &b) {
            if to >= last_b {
                found[at] = Some(to);
                parts.push((last_a..at, last_b..to));
                (last_a, last_b) = (at + 1, to + 1);
            }
        }
        if !parts.is_empty() {
            parts.push((last_a..a.end, last_b..b.end));
            places.extend(parts);
        }
    }
    found
}

/// The most lines that both have in the same order.
fn longest<T: Eq>(
    old: &[T],
    new: &[T],
    a: Range<usize>,
    b: Range<usize>,
    found: &mut [Option<usize>],
) {
    let (old, new) = (&old[a.clone()], &new[b.clone()]);
    let width = new.len() + 1;
    let mut lengths = vec![0_u32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lengths[i * width + j] = if old[i] == new[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            found[a.start + i] = Some(b.start + j);
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
}

/// The lines that both have exactly once in these ranges.
fn unique<T: Eq + Hash>(
    old: &[T],
    new: &[T],
    a: &Range<usize>,
    b: &Range<usize>,
) -> Vec<(usize, usize)> {
    fn once<'a, T: Eq + Hash>(
        text: &'a [T],
        range: &Range<usize>,
    ) -> HashMap<&'a T, Option<usize>> {
        let mut places = HashMap::new();
        for index in range.clone() {
            let place = places.entry(&text[index]);
            place.and_modify(|at| *at = None).or_insert(Some(index));
        }
        places
    }
    let (in_old, in_new) = (once(old, a), once(new, b));
    let both = in_old.iter().filter_map(|(line, at)| {
        let to = in_new.get(line).copied().flatten()?;
        Some(((*at)?, to))
    });
    let mut both: Vec<_> = both.collect();
    both.sort_unstable();
    both
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_found_again_after_other_changes() {
        let lines = |text: &str| text.chars().collect::<Vec<_>>();
        let found = align(&lines("a}b}c"), &lines("x}a}yb}"));
        assert_eq!(found, [Some(2), Some(3), Some(5), Some(6), None]);
        assert_eq!(align(&lines("ab"), &lines("")), [None, None]);

        // Too many for comparing all pairs.
        let old: Vec<_> = (0..4000).map(|n| if n % 2 == 0 { 0 } else { n }).collect();
        let mut new = old.clone();
        new.splice(0..1, [7001, 7002, 7003]);
        new[3000] = 8000;
        new.push(9000);
        let found = align(&old, &new);
        assert_eq!(found[0], None);
        let is_right = |at: usize| found[at] == Some(at + 2) || at + 2 == 3000;
        assert!((1..4000).all(is_right));
    }
}
