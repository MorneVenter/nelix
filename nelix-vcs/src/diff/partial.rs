//! Takes over some of the changes between two texts, to stage or unstage them.

use std::ops::Range;

use imara_diff::Hunk;
use nelix_core::Rope;

use super::{compute, line_cache::InternedRopeLines};

/// The changes between two texts. `None` if they are too large to compare.
pub fn line_hunks(before: &Rope, after: &Rope) -> Option<Vec<Hunk>> {
    let lines = InternedRopeLines::new(before.clone(), after.clone());
    let mut diff = imara_diff::Diff::default();
    compute(&mut diff, lines.interned_lines()?);
    Some(diff.hunks().collect())
}

/// Finds the line that a line of `after` was before. The inner `None` means that the line was added
/// or changed, the outer one that the texts are too large.
pub fn line_before(before: &Rope, after: &Rope, line: u32) -> Option<Option<u32>> {
    let hunks = line_hunks(before, after)?;
    let next = hunks.partition_point(|hunk| hunk.after.end <= line);
    if hunks
        .get(next)
        .is_some_and(|hunk| hunk.after.start <= line && !hunk.after.is_empty())
    {
        return Some(None);
    }
    let last = next.checked_sub(1).map(|last| &hunks[last]);
    let line = last.map_or(line, |hunk| hunk.before.end + (line - hunk.after.end));
    Some(Some(line))
}

/// Makes the changes from `base` to `text` that touch `lines` of `text`, which are pairs of a
/// first and a last line. Returns the new text and how many changes there were, or `None` if the
/// texts are too large.
pub fn take_changes(base: &Rope, text: &Rope, lines: &[(usize, usize)]) -> Option<(Rope, usize)> {
    let mut hunks = line_hunks(base, text)?;
    hunks.retain(|hunk| touches(&hunk.after, text, lines));
    let changed = replace(base, hunks.iter().map(|it| (&it.before, text, &it.after)));
    Some((changed, hunks.len()))
}

/// Undoes the changes from `base` to `changed` that touch `lines` of `text`, which is a later
/// version of `changed`. Returns the same as [`take_changes`].
pub fn drop_changes(
    base: &Rope,
    changed: &Rope,
    text: &Rope,
    lines: &[(usize, usize)],
) -> Option<(Rope, usize)> {
    let mut hunks = line_hunks(base, changed)?;
    let later = line_hunks(changed, text)?;
    hunks.retain(|hunk| {
        let start = follow(&later, hunk.after.start, false);
        let end = follow(&later, hunk.after.end, true);
        touches(&(start..end.max(start)), text, lines)
    });
    let kept = replace(
        changed,
        hunks.iter().map(|it| (&it.after, base, &it.before)),
    );
    Some((kept, hunks.len()))
}

/// Where the start of a line is after some changes. If the line was changed, this is the start or
/// the end of what replaced it.
fn follow(hunks: &[Hunk], line: u32, is_end: bool) -> u32 {
    let next = hunks.partition_point(|hunk| hunk.before.end <= line);
    if let Some(hunk) = hunks.get(next)
        && hunk.before.start < line
    {
        return if is_end {
            hunk.after.end
        } else {
            hunk.after.start
        };
    }
    match next.checked_sub(1).map(|last| &hunks[last]) {
        // What was added right after a change isn't part of it.
        Some(hunk) if is_end && hunk.before.is_empty() && hunk.before.end == line => {
            hunk.after.start
        }
        Some(hunk) => hunk.after.end + (line - hunk.before.end),
        None => line,
    }
}

/// Whether a change is on one of the lines, or was removed right above one.
fn touches(change: &Range<u32>, text: &Rope, lines: &[(usize, usize)]) -> bool {
    let last_line = text.len_lines().saturating_sub(1);
    let start = (change.start as usize).min(last_line);
    let end = (change.end as usize).max(start + 1);
    lines
        .iter()
        .any(|&(first, last)| start <= last && first < end)
}

/// Replaces ranges of lines, which are in order, by lines of another text.
fn replace<'a>(
    text: &Rope,
    changes: impl DoubleEndedIterator<Item = (&'a Range<u32>, &'a Rope, &'a Range<u32>)>,
) -> Rope {
    let chars = |text: &Rope, lines: &Range<u32>| {
        text.line_to_char(lines.start as usize)..text.line_to_char(lines.end as usize)
    };
    let mut result = text.clone();
    // From the end, so that the positions before stay the same.
    for (lines, source, source_lines) in changes.rev() {
        let range = chars(text, lines);
        let start = range.start;
        result.remove(range);
        let replacement = source.slice(chars(source, source_lines));
        let mut position = start;
        for chunk in replacement.chunks() {
            result.insert(position, chunk);
            position += chunk.chars().count();
        }
    }
    result
}

#[cfg(test)]
mod test {
    use super::*;

    fn take(base: &str, text: &str, lines: &[(usize, usize)]) -> (String, usize) {
        let (text, count) = take_changes(&base.into(), &text.into(), lines).unwrap();
        (text.to_string(), count)
    }

    fn drop(base: &str, changed: &str, text: &str, line: usize) -> (String, usize) {
        let lines = [(line, line)];
        let (text, count) =
            drop_changes(&base.into(), &changed.into(), &text.into(), &lines).unwrap();
        (text.to_string(), count)
    }

    #[test]
    fn takes_only_the_changes_on_the_lines() {
        let base = "a\nb\nc\nd\ne\n";
        let text = "A\nb\nnew\nc\nd\nE\n";
        assert_eq!(take(base, text, &[(0, 0)]), ("A\nb\nc\nd\ne\n".into(), 1));
        assert_eq!(
            take(base, text, &[(2, 2)]),
            ("a\nb\nnew\nc\nd\ne\n".into(), 1)
        );
        assert_eq!(take(base, text, &[(1, 1), (3, 4)]), (base.into(), 0));
        assert_eq!(take(base, text, &[(0, 2), (5, 5)]), (text.into(), 3));
    }

    #[test]
    fn finds_lines_from_before() {
        let before = "a\nb\nc\nd\n".into();
        let after = "new\na\nc\nD\n".into();
        let lines = (0..5).map(|line| line_before(&before, &after, line).unwrap());
        assert_eq!(
            lines.collect::<Vec<_>>(),
            [None, Some(0), Some(2), None, Some(4)]
        );
    }

    #[test]
    fn a_removal_is_on_the_line_below_it() {
        assert_eq!(take("a\nb\nc\n", "a\nc\n", &[(1, 1)]), ("a\nc\n".into(), 1));
        assert_eq!(take("a\nb\nc\n", "a\nc\n", &[(0, 0)]).1, 0);
        // At the end there is no line below it.
        assert_eq!(take("a\nb", "a\n", &[(1, 1)]), ("a\n".into(), 1));
        assert_eq!(take("a\n", "", &[(0, 0)]), (String::new(), 1));
    }

    #[test]
    fn final_newlines_and_empty_texts_are_kept_exactly() {
        assert_eq!(take("", "a\nb", &[(1, 1)]), ("a\nb".into(), 1));
        assert_eq!(take("a\nb", "a\nb\n", &[(1, 1)]), ("a\nb\n".into(), 1));
        assert_eq!(
            take("a\r\nb\r\n", "a\r\nü\r\n", &[(1, 1)]),
            ("a\r\nü\r\n".into(), 1)
        );
    }

    #[test]
    fn drops_changes_where_they_are_in_the_later_text() {
        let base = "a\nb\nc\nd\ne\n";
        let changed = "A\nb\nc\nd\nE\n";
        // Two lines were added at the top and one before the last since.
        let text = "x\ny\nA\nb\nc\nd\nz\nE\n";
        assert_eq!(drop(base, changed, text, 2), ("a\nb\nc\nd\nE\n".into(), 1));
        assert_eq!(drop(base, changed, text, 7), ("A\nb\nc\nd\ne\n".into(), 1));
        for line in [0, 1, 3, 4, 5, 6] {
            assert_eq!(drop(base, changed, text, line), (changed.into(), 0));
        }
    }

    #[test]
    fn drops_a_change_that_was_changed_again() {
        assert_eq!(
            drop("a\nb\nc\n", "a\nB\nc\n", "a\nBB\nBB\nc\n", 2),
            ("a\nb\nc\n".into(), 1)
        );
        // A staged removal.
        assert_eq!(
            drop("a\nb\nc\n", "a\nc\n", "a\nc\n", 1),
            ("a\nb\nc\n".into(), 1)
        );
    }
}
