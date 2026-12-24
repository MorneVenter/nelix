//! Line numbers as the protocol counts them.
//!
//! For the protocol a line ends with `\n`, `\r\n` or a `\r` on its own. The rope doesn't count the
//! last one or, with the `unicode-lines` feature, counts more characters than these. The few places
//! where they differ are collected once per text, so that lookups stay fast.

use std::{cell::RefCell, rc::Rc};

use nelix_core::{ChangeSet, Operation, Rope, line_ending::UNICODE_LINES};

/// The line endings that only the rope counts, or that only the protocol does.
const DIFFERENT: &[char] = if UNICODE_LINES {
    &['\u{000B}', '\u{000C}', '\u{0085}', '\u{2028}', '\u{2029}']
} else {
    &['\r']
};

thread_local! {
    /// Many positions in the same text are usually converted in a row.
    static LAST: RefCell<Option<(Rope, Rc<[usize]>)>> = const { RefCell::new(None) };
}

pub(crate) struct Lines<'a> {
    doc: &'a Rope,
    /// The characters after the line endings that are counted differently, in order.
    different: Rc<[usize]>,
}

impl<'a> Lines<'a> {
    pub fn new(doc: &'a Rope) -> Self {
        let different = LAST.with_borrow_mut(|last| match last {
            Some((text, different)) if text.is_instance(doc) => different.clone(),
            _ => {
                let different = find_different(doc);
                *last = Some((doc.clone(), different.clone()));
                different
            }
        });
        Self { doc, different }
    }

    /// Prepares lookups in `new`, which `changes` made from `old`, without searching all of it. In a
    /// file of 200 MB that would take longer than a key press may.
    pub fn follow_edit(old: &Rope, new: &Rope, changes: &ChangeSet) {
        LAST.with_borrow_mut(|last| {
            if let Some((text, different)) = last
                && text.is_instance(old)
            {
                let different = map_different(different, old, new, changes);
                *last = Some((new.clone(), different));
            }
        });
    }

    pub fn len(&self) -> usize {
        if UNICODE_LINES {
            self.doc.len_lines() - self.different.len()
        } else {
            self.doc.len_lines() + self.different.len()
        }
    }

    /// The line that a character is in.
    pub fn at_char(&self, char_idx: usize) -> usize {
        let line = self.doc.char_to_line(char_idx);
        let before = self.different.partition_point(|&start| start <= char_idx);
        if UNICODE_LINES {
            line - before
        } else {
            line + before
        }
    }

    /// The first character of a line, which has to exist.
    pub fn start_char(&self, line: usize) -> usize {
        // The line after each of the different line endings goes up, so it can be searched.
        let before = self
            .different
            .partition_point(|&start| self.at_char(start) < line);
        if UNICODE_LINES {
            return self.doc.line_to_char(line + before);
        }
        match self.different.get(before) {
            Some(&start) if self.at_char(start) == line => start,
            _ => self.doc.line_to_char(line - before),
        }
    }

    /// The end of a line, before its line ending.
    pub fn end_char(&self, line: usize) -> usize {
        if line + 1 >= self.len() {
            return self.doc.len_chars();
        }
        let next = self.start_char(line + 1);
        let is_crlf = next >= 2 && self.doc.slice(next - 2..next) == "\r\n";
        next - if is_crlf { 2 } else { 1 }
    }
}

fn find_different(doc: &Rope) -> Rc<[usize]> {
    let mut found = Vec::new();
    let mut chunk_start = 0;
    for chunk in doc.chunks() {
        if !UNICODE_LINES && !has_lone_cr(chunk.as_bytes()) {
            chunk_start += chunk.len();
            continue;
        }
        for (idx, ending) in chunk.match_indices(DIFFERENT) {
            let end = idx + ending.len();
            // The rope never splits `\r\n` between chunks.
            if ending != "\r" || chunk.as_bytes().get(end) != Some(&b'\n') {
                found.push(doc.byte_to_char(chunk_start + end));
            }
        }
        chunk_start += chunk.len();
    }
    found.into()
}

/// The same as `find_different(new)`, but only looks at the text around the changes.
fn map_different(different: &[usize], old: &Rope, new: &Rope, changes: &ChangeSet) -> Rc<[usize]> {
    let mut found = Vec::with_capacity(different.len());
    let look_at = |found: &mut Vec<usize>, start: usize, len: usize| {
        let mut chars = new.chars_at(start).peekable();
        for idx in start..start + len {
            let Some(c) = chars.next() else { break };
            if DIFFERENT.contains(&c) && (c != '\r' || chars.peek() != Some(&'\n')) {
                found.push(idx + 1);
            }
        }
    };
    let (mut old_pos, mut new_pos) = (0, 0);
    let retain = |found: &mut Vec<usize>, old_pos: usize, new_pos: usize, len: usize| {
        // The last character may be a `\r` that is followed by something else now.
        let kept_end = old_pos + len;
        let first = different.partition_point(|&end| end <= old_pos);
        let last = different.partition_point(|&end| end < kept_end);
        found.extend(
            different[first..last]
                .iter()
                .map(|end| end - old_pos + new_pos),
        );
        look_at(found, new_pos + len - 1, 1);
    };
    for change in changes.changes() {
        match change {
            Operation::Retain(len) => {
                if *len > 0 {
                    retain(&mut found, old_pos, new_pos, *len);
                }
                old_pos += len;
                new_pos += len;
            }
            Operation::Delete(len) => old_pos += len,
            Operation::Insert(text) => {
                let len = text.chars().count();
                look_at(&mut found, new_pos, len);
                new_pos += len;
            }
        }
    }
    let rest = old.len_chars() - old_pos;
    if rest > 0 {
        retain(&mut found, old_pos, new_pos, rest);
    }
    found.into()
}

/// This runs over the whole text. Without an early return the compiler can compare
/// many bytes at once, which makes it several times faster.
fn has_lone_cr(chunk: &[u8]) -> bool {
    let next = chunk.iter().skip(1);
    let is_lone = |(byte, next): (&u8, &u8)| (*byte == b'\r') & (*next != b'\n');
    let found = chunk
        .iter()
        .zip(next)
        .map(is_lone)
        .fold(false, |a, b| a | b);
    found || chunk.last() == Some(&b'\r')
}

#[cfg(test)]
pub(crate) mod test {
    use super::*;

    /// The start and end of each line, found character by character.
    fn expected(text: &str) -> Vec<(usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        let (mut lines, mut start, mut i) = (Vec::new(), 0, 0);
        while i < chars.len() {
            let len = match (chars[i], chars.get(i + 1)) {
                ('\r', Some('\n')) => 2,
                ('\r' | '\n', _) => 1,
                _ => {
                    i += 1;
                    continue;
                }
            };
            lines.push((start, i));
            i += len;
            start = i;
        }
        lines.push((start, chars.len()));
        lines
    }

    #[test]
    fn lines_end_where_the_protocol_says() {
        let long = "aé\r\n\rb\n\u{2028}\u{000B}".repeat(2000);
        for text in [
            "",
            "a",
            "\r",
            "\n",
            "\r\n",
            "a\rb",
            "a\rb\r",
            "a\nb\rc\r\nd",
            "\r\r\n\n\r",
            "é\r\r🎄\n\u{2028}a\u{0085}\rb\u{000C}",
            &long,
        ] {
            let doc = Rope::from(text);
            let lines = Lines::new(&doc);
            let expected = expected(text);
            assert_eq!(lines.len(), expected.len(), "{text:?}");
            for (line, &(start, end)) in expected.iter().enumerate() {
                assert_eq!((lines.start_char(line), lines.end_char(line)), (start, end));
                assert_eq!((lines.at_char(start), lines.at_char(end)), (line, line));
            }
        }
    }

    /// Checks what is remembered about a text against the text itself.
    pub(crate) fn assert_up_to_date(doc: &Rope) {
        LAST.with_borrow(|last| {
            let (text, different) = last.as_ref().unwrap();
            assert!(text.is_instance(doc));
            assert_eq!(*different, find_different(doc), "{doc:?}");
        });
    }

    #[test]
    fn an_edited_text_is_looked_at_again() {
        let mut doc = Rope::from("a\rb");
        assert_eq!(Lines::new(&doc).len(), 2);
        doc.remove(1..2);
        assert_eq!(Lines::new(&doc).len(), 1);
    }
}
