//! Finds the conflicts that git leaves in a file when it can't merge two changes.

use std::ops::Range;

use crate::{Rope, RopeSlice};

/// Two versions of the same lines, with the markers around them. The ranges are lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Starts at the `<<<<<<<` line and ends after the `>>>>>>>` line.
    pub lines: Range<usize>,
    /// The version of the current branch.
    pub ours: Range<usize>,
    /// The original text, which is only there in the `diff3` style.
    pub base: Option<Range<usize>>,
    /// The version that is merged into it.
    pub theirs: Range<usize>,
}

/// Which version of a conflict to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
    /// Ours and then theirs.
    Both,
}

impl Conflict {
    /// The lines that are left of the conflict.
    pub fn keep(&self, side: Side) -> Vec<Range<usize>> {
        match side {
            Side::Ours => vec![self.ours.clone()],
            Side::Theirs => vec![self.theirs.clone()],
            Side::Both => vec![self.ours.clone(), self.theirs.clone()],
        }
    }
}

/// Finds all complete conflicts, in the order they are in.
pub fn find(text: &Rope) -> Vec<Conflict> {
    let mut conflicts = Vec::new();
    // What was found of a conflict so far: where it starts, and the lines of the other markers.
    let mut start: Option<usize> = None;
    let mut base: Option<usize> = None;
    let mut middle: Option<usize> = None;
    for (number, line) in text.lines().enumerate() {
        let Some(marker) = marker(line) else {
            continue;
        };
        match (marker, start, middle) {
            // Also when the one before has no end.
            ('<', ..) => (start, base, middle) = (Some(number), None, None),
            ('|', Some(_), None) if base.is_none() => base = Some(number),
            ('=', Some(_), None) => middle = Some(number),
            ('>', Some(first), Some(middle_line)) => {
                conflicts.push(Conflict {
                    lines: first..number + 1,
                    ours: first + 1..base.unwrap_or(middle_line),
                    base: base.map(|base| base + 1..middle_line),
                    theirs: middle_line + 1..number,
                });
                (start, base, middle) = (None, None, None);
            }
            _ => (),
        }
    }
    conflicts
}

/// The character that a line has seven of, if it is a marker.
fn marker(line: RopeSlice) -> Option<char> {
    let mut chars = line.chars();
    let first = chars
        .next()
        .filter(|it| matches!(it, '<' | '|' | '=' | '>'))?;
    let is_long_enough = chars.by_ref().take(6).filter(|it| *it == first).count() == 6;
    let ends = |next: Option<char>| next.is_none_or(char::is_whitespace);
    (is_long_enough && ends(chars.next())).then_some(first)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn finds_both_styles() {
        let text = "a\n<<<<<<< HEAD\nours\n=======\ntheirs 1\ntheirs 2\n>>>>>>> other\nb\n\
                    <<<<<<<\n||||||| 123\nbase\n=======\n>>>>>>>";
        assert_eq!(
            find(&text.into()),
            [
                Conflict {
                    lines: 1..7,
                    ours: 2..3,
                    base: None,
                    theirs: 4..6,
                },
                Conflict {
                    lines: 8..13,
                    ours: 9..9,
                    base: Some(10..11),
                    theirs: 12..12,
                },
            ]
        );
        let windows = text.replace('\n', "\r\n");
        assert_eq!(find(&windows.into()).len(), 2);
    }

    #[test]
    fn ignores_what_is_incomplete() {
        for text in [
            "",
            "<<<<<<< HEAD\nours\n=======\ntheirs\n",
            "=======\n>>>>>>> other\n",
            "<<<<<<< HEAD\n>>>>>>> other\n",
            "<<<<<<<< HEAD\n========\n>>>>>>>> other\n",
            " <<<<<<< HEAD\n=======\n>>>>>>> other\n",
            "<<<<<<<HEAD\n=======\n>>>>>>> other\n",
            "Title\n=======\n",
        ] {
            assert_eq!(find(&text.into()), [], "{text}");
        }
        // The first one is incomplete, but not the second.
        let text = "<<<<<<< a\n=======\n<<<<<<< b\n=======\n>>>>>>> c\n";
        assert_eq!(find(&text.into())[0].lines, 2..5);
    }

    #[test]
    fn keeps_what_was_chosen() {
        let text = "<<<<<<< a\n1\n||||||| b\n2\n=======\n3\n>>>>>>> c\n";
        let conflict = &find(&text.into())[0];
        assert_eq!(conflict.keep(Side::Ours), std::slice::from_ref(&(1..2)));
        assert_eq!(conflict.keep(Side::Theirs), std::slice::from_ref(&(5..6)));
        assert_eq!(conflict.keep(Side::Both), [1..2, 5..6]);
    }
}
