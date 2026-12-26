//! What is tidied up in a text when it is saved.

use nelix_stdx::rope::RopeSliceExt as _;

use crate::{LineEnding, Rope, Selection, Transaction, line_ending};

/// Removes the whitespace at the end of lines.
pub fn trim_trailing_whitespace(text: &Rope) -> Transaction {
    let mut pos = 0;
    Transaction::delete(
        text,
        text.lines().filter_map(|line| {
            let line_end_len_chars = line_ending::get_line_ending(&line)
                .map(|le| le.len_chars())
                .unwrap_or_default();
            // Char after the last non-whitespace character or the beginning of the line if the
            // line is all whitespace:
            let first_trailing_whitespace =
                pos + line.last_non_whitespace_char().map_or(0, |idx| idx + 1);
            pos += line.len_chars();
            // Char before the line ending character(s), or the final char in the text if there
            // is no line-ending on this line:
            let line_end = pos - line_end_len_chars;
            if first_trailing_whitespace != line_end {
                Some((first_trailing_whitespace, line_end))
            } else {
                None
            }
        }),
    )
}

/// Trims any extra line endings after the last one. `None` if there are none.
pub fn trim_final_newlines(rope: &Rope) -> Option<Transaction> {
    let mut text = rope.slice(..);
    let mut total_char_len = 0;
    let mut final_char_len = 0;
    while let Some(line_ending) = line_ending::get_line_ending(&text) {
        total_char_len += line_ending.len_chars();
        final_char_len = line_ending.len_chars();
        text = text.slice(..text.len_chars() - line_ending.len_chars());
    }
    let chars_to_delete = total_char_len - final_char_len;
    let end = rope.len_chars();
    (chars_to_delete != 0)
        .then(|| Transaction::delete(rope, [(end - chars_to_delete, end)].into_iter()))
}

/// Ends the last line with a line ending. `None` if it has one, or if the text is empty.
pub fn insert_final_newline(text: &Rope, line_ending: LineEnding) -> Option<Transaction> {
    let is_missing =
        text.len_chars() > 0 && line_ending::get_line_ending(&text.slice(..)).is_none();
    let end = Selection::point(text.len_chars());
    is_missing.then(|| Transaction::insert(text, &end, line_ending.as_str().into()))
}
