//! Finding the words that differ between lines.

use std::ops::Range;

use imara_diff::{Algorithm, Diff, InternedInput, TokenSource};
use nelix_core::RopeSlice;

/// More text than this is only compared by line.
const MAX_BYTES: usize = 20_000;

/// Finds what differs between lines that replaced each other, as ranges of characters in both.
/// They are empty if hardly anything is the same, because then the whole lines are different.
pub fn changed_words(before: RopeSlice, after: RopeSlice) -> [Vec<Range<usize>>; 2] {
    let sizes = [before.len_bytes(), after.len_bytes()];
    if sizes.iter().any(|&size| size == 0 || size > MAX_BYTES) {
        return Default::default();
    }
    let texts = [before.to_string(), after.to_string()];
    let input = InternedInput::new(Words(&texts[0]), Words(&texts[1]));
    let diff = Diff::compute(Algorithm::Histogram, &input);
    let hunks: Vec<_> = diff.hunks().collect();

    let words = [&texts[0], &texts[1]].map(|text| Words(text).tokenize().collect::<Vec<_>>());
    let changed = [
        to_ranges(&words[0], hunks.iter().map(|hunk| hunk.before.clone())),
        to_ranges(&words[1], hunks.iter().map(|hunk| hunk.after.clone())),
    ];
    let visible = |words: &[&str], len: fn(&str) -> usize| -> usize {
        let words = words.iter().filter(|word| !word.trim().is_empty());
        words.map(|word| len(word)).sum()
    };
    let len = |word: &str| word.chars().count();
    let is_similar = [0, 1].into_iter().any(|side| {
        let all = visible(&words[side], len);
        let differs: usize = changed[side].iter().map(|range| range.1).sum();
        // A third or more is the same.
        (all - differs.min(all)) * 3 >= all && all > 0
    });
    if !is_similar {
        return Default::default();
    }
    changed.map(|ranges| ranges.into_iter().map(|range| range.0).collect())
}

/// Joins changed words with only blanks between them. Returns each range of characters, and how
/// many of them aren't blank.
fn to_ranges(
    words: &[&str],
    changed: impl Iterator<Item = Range<u32>>,
) -> Vec<(Range<usize>, usize)> {
    let mut ranges: Vec<(Range<usize>, usize)> = Vec::new();
    let mut position = 0;
    let mut next = 0;
    let mut has_text_between = true;
    for hunk in changed {
        while next < hunk.start as usize {
            position += words[next].chars().count();
            has_text_between |= !words[next].trim().is_empty() || words[next].contains('\n');
            next += 1;
        }
        let start = position;
        let mut visible = 0;
        while next < hunk.end as usize {
            let len = words[next].chars().count();
            position += len;
            if !words[next].trim().is_empty() {
                visible += len;
            }
            next += 1;
        }
        if start == position {
            continue;
        }
        match ranges.last_mut() {
            Some((range, count)) if !has_text_between => {
                range.end = position;
                *count += visible;
            }
            _ => ranges.push((start..position, visible)),
        }
        has_text_between = false;
    }
    ranges
}

/// Names and numbers, blanks, and every other character on its own.
struct Words<'a>(&'a str);

impl<'a> TokenSource for Words<'a> {
    type Token = &'a str;
    type Tokenizer = WordIter<'a>;

    fn tokenize(&self) -> Self::Tokenizer {
        WordIter(self.0)
    }

    fn estimate_tokens(&self) -> u32 {
        (self.0.len() / 3) as u32
    }
}

struct WordIter<'a>(&'a str);

impl<'a> Iterator for WordIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let kind = |ch: char| match ch {
            ch if ch.is_alphanumeric() || ch == '_' => 0,
            '\n' | '\r' => 1,
            ch if ch.is_whitespace() => 2,
            _ => 3,
        };
        let first = self.0.chars().next()?;
        let len = match kind(first) {
            3 => first.len_utf8(),
            kind_of_first => self
                .0
                .find(|ch| kind(ch) != kind_of_first)
                .unwrap_or(self.0.len()),
        };
        let (word, rest) = self.0.split_at(len);
        self.0 = rest;
        Some(word)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn check(before: &str, after: &str, expected: [&[&str]; 2]) {
        let ranges = changed_words(before.into(), after.into());
        for ((ranges, text), expected) in ranges.iter().zip([before, after]).zip(expected) {
            let words = ranges.iter().map(|range| {
                let chars = text.chars().skip(range.start).take(range.len());
                chars.collect::<String>()
            });
            assert_eq!(words.collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn finds_changed_words() {
        check(
            "let älter = old_value(1);\n",
            "let älter = new_value(1, 2);\n",
            [&["old_value"], &["new_value", ", 2"]],
        );
        check("a b c d\n", "a x y d\n", [&["b c"], &["x y"]]);
        check("same same\n", "same\n", [&[" same"], &[]]);
    }

    #[test]
    fn different_lines_have_no_changed_words() {
        check("one two three\n", "vier fünf sechs\n", [&[], &[]]);
        check("", "new\n", [&[], &[]]);
    }
}
