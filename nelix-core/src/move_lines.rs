//! Moving whole lines up or down past the lines next to them.

use std::ops::Range as LineRange;

use crate::{
    Change, Range, Rope, RopeSlice, Selection, Tendril, Transaction, folding::ClosedFolds,
    line_ending::get_line_ending, movement::Direction,
};

/// Lines that stay together: one line, or a closed fold with its header.
#[derive(Debug, Clone)]
struct Unit {
    lines: LineRange<usize>,
    is_selected: bool,
}

/// What moving lines does to a text.
#[derive(Debug)]
pub struct MovedLines {
    pub transaction: Transaction,
    /// The old lines of each part, with its new first line.
    parts: Vec<(LineRange<usize>, usize)>,
}

impl MovedLines {
    /// Where the old line `line` is now.
    pub fn new_line(&self, line: usize) -> usize {
        self.parts
            .iter()
            .find(|(lines, _)| lines.contains(&line))
            .map_or(line, |(lines, start)| start + line - lines.start)
    }
}

/// Moves the lines with a selection by `count` lines, or as far as they can go. The selection goes
/// along. A closed fold counts as one line. Returns `None` if nothing can move.
///
/// `line_ending` is used if a last line without one gets another line below it.
pub fn move_lines(
    text: &Rope,
    selection: &Selection,
    direction: Direction,
    count: usize,
    folds: &ClosedFolds,
    line_ending: &str,
) -> Option<MovedLines> {
    let slice = text.slice(..);
    let units = units(slice, selection, direction, count, folds);
    let len = units.len();

    // How many of the selected units are before each other one, now and afterwards. Selected units
    // go past `count` others.
    let selected: Vec<usize> = (0..len).filter(|&index| units[index].is_selected).collect();
    let others: Vec<usize> = (0..len)
        .filter(|&index| !units[index].is_selected)
        .collect();
    let mut order = Vec::with_capacity(len);
    let mut next_other = 0;
    for &index in &selected {
        // The other units before this one.
        let before = others.partition_point(|&other| other < index);
        let before = match direction {
            Direction::Forward => before.saturating_add(count).min(others.len()),
            Direction::Backward => before.saturating_sub(count),
        };
        order.extend_from_slice(&others[next_other..before.max(next_other)]);
        next_other = next_other.max(before);
        order.push(index);
    }
    order.extend_from_slice(&others[next_other..]);
    if order.iter().copied().eq(0..len) {
        return None;
    }

    let start = |unit: &Unit| slice.line_to_char(unit.lines.start);
    let end = |unit: &Unit| slice.line_to_char(unit.lines.end);
    let first = units.first()?;
    let last = units.last()?;
    let last_line = slice.slice(start(last)..end(last));
    let needs_ending = last.lines.end == slice.len_lines() && get_line_ending(&last_line).is_none();

    // The new text of each unit, if it isn't the same.
    let last_index = *order.last()?;
    let text_of = |index: usize| -> (usize, &str) {
        let unit = &units[index];
        let content = slice.slice(start(unit)..end(unit));
        match (needs_ending, index == last_index, index == len - 1) {
            (true, true, false) => {
                let ending =
                    get_line_ending(&content).map_or(0, |ending| ending.as_str().chars().count());
                (content.len_chars() - ending, "")
            }
            (true, false, true) => (content.len_chars(), line_ending),
            _ => (content.len_chars(), ""),
        }
    };

    let mut new_starts = vec![0; len];
    let mut parts = Vec::with_capacity(len);
    let (mut position, mut line) = (start(first), first.lines.start);
    for &index in &order {
        let unit = &units[index];
        new_starts[index] = position;
        parts.push((unit.lines.clone(), line));
        let (chars, added) = text_of(index);
        position += chars + added.chars().count();
        line += unit.lines.len();
    }

    let selection = selection.clone().transform(|range| {
        let new_position = |char_idx: usize, unit: &Unit, index: usize| {
            let (chars, added) = text_of(index);
            let offset = (char_idx - start(unit)).min(chars + added.chars().count());
            new_starts[index] + offset
        };
        let find = |char_idx: usize| {
            units.iter().enumerate().find(|(_, unit)| {
                start(unit) <= char_idx && char_idx < end(unit).max(start(unit) + 1)
            })
        };
        let from = range.from();
        let Some((index, unit)) = find(from) else {
            // The end of a last line without a line ending.
            return match range.is_empty() && from == end(last) && needs_ending {
                true => Range::point(new_position(from, last, len - 1)),
                false => range,
            };
        };
        let new_from = new_position(from, unit, index);
        let new_to = match range.is_empty() {
            true => new_from,
            false => find(range.to() - 1).map_or(new_from, |(index, unit)| {
                new_position(range.to(), unit, index)
            }),
        };
        Range::new(new_from, new_to).with_direction(range.direction())
    });

    let changes = changes(slice, &units, &order, text_of);
    let transaction = Transaction::change(text, changes.into_iter()).with_selection(selection);
    Some(MovedLines { transaction, parts })
}

/// The lines that are involved, in units.
fn units(
    text: RopeSlice,
    selection: &Selection,
    direction: Direction,
    count: usize,
    folds: &ClosedFolds,
) -> Vec<Unit> {
    // There is nothing to move on the empty line after a final line ending.
    let mut lines = text.len_lines();
    if text.line(lines - 1).len_chars() == 0 {
        lines -= 1;
    }
    let mut selected: Vec<LineRange<usize>> = selection
        .iter()
        .map(|range| range.line_range(text))
        .filter(|&(first, _)| first < lines)
        .map(|(first, last)| first..(last + 1).min(lines))
        .collect();
    selected.sort_unstable_by_key(|range| range.start);
    let (Some(first), Some(last)) = (
        selected.first().map(|range| range.start),
        selected.iter().map(|range| range.end - 1).max(),
    ) else {
        return Vec::new();
    };
    let (first, last) = match direction {
        Direction::Forward => (first, folds.step_lines(text, last, direction, count)),
        Direction::Backward => (folds.step_lines(text, first, direction, count), last),
    };

    let mut units = Vec::new();
    let mut line = first;
    let mut next_selected = 0;
    while line <= last && line < lines {
        let end = (line + 1 + folds.hidden_lines_below(text, line)).min(lines);
        while selected
            .get(next_selected)
            .is_some_and(|range| range.end <= line)
        {
            next_selected += 1;
        }
        let is_selected = selected[next_selected..]
            .iter()
            .take_while(|range| range.start < end)
            .any(|range| range.end > line);
        units.push(Unit {
            lines: line..end,
            is_selected,
        });
        line = end;
    }
    units
}

/// Edits that leave the selected units in place and move the others, so that everything that is
/// attached to the selected text stays with it.
fn changes<'a>(
    text: RopeSlice,
    units: &[Unit],
    order: &[usize],
    text_of: impl Fn(usize) -> (usize, &'a str),
) -> Vec<Change> {
    let start = |index: usize| text.line_to_char(units[index].lines.start);
    let end = |index: usize| text.line_to_char(units[index].lines.end);
    let new_text = |index: usize| -> Tendril {
        let (chars, added) = text_of(index);
        let content = text.slice(start(index)..start(index) + chars);
        content.chunks().chain([added]).collect()
    };
    let mut changes: Vec<Change> = Vec::new();
    let mut push = |from: usize, to: usize, new: Tendril| match changes.last_mut() {
        Some((_, last_to, last_new)) if *last_to == from => {
            *last_to = to;
            if !new.is_empty() {
                last_new.get_or_insert_default().push_str(&new);
            }
        }
        _ => changes.push((from, to, (!new.is_empty()).then_some(new))),
    };

    // Between two selected units, the ones that are there now make place for the ones that belong
    // there.
    let is_selected = |index: &usize| units[*index].is_selected;
    let mut old = (0..units.len()).peekable();
    let mut new = order.iter().copied().peekable();
    loop {
        let old_gap: Vec<_> = std::iter::from_fn(|| old.next_if(|it| !is_selected(it))).collect();
        let new_gap: Vec<_> = std::iter::from_fn(|| new.next_if(|it| !is_selected(it))).collect();
        let position = match (old_gap.first(), old.peek()) {
            (Some(&index), _) | (None, Some(&index)) => start(index),
            (None, None) => end(units.len() - 1),
        };
        if old_gap != new_gap {
            let kept_start = old_gap
                .iter()
                .zip(&new_gap)
                .take_while(|(old, new)| old == new)
                .count();
            let kept_end = old_gap[kept_start..]
                .iter()
                .rev()
                .zip(new_gap[kept_start..].iter().rev())
                .take_while(|(old, new)| old == new)
                .count();
            let old_gap = &old_gap[kept_start..old_gap.len() - kept_end];
            let inserted = &new_gap[kept_start..new_gap.len() - kept_end];
            let from = old_gap.first().map_or_else(
                || match kept_start {
                    0 => position,
                    _ => end(new_gap[kept_start - 1]),
                },
                |&index| start(index),
            );
            let to = old_gap.last().map_or(from, |&index| end(index));
            let inserted: Tendril = inserted.iter().map(|&index| new_text(index)).collect();
            push(from, to, inserted);
        }
        let (Some(index), Some(_)) = (old.next(), new.next()) else {
            break;
        };
        let (chars, added) = text_of(index);
        if start(index) + chars < end(index) || !added.is_empty() {
            push(start(index) + chars, end(index), added.into());
        }
    }
    changes
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{folding::FoldRange, test};

    /// Moves the lines in a text with marked selections, as in `test::print`.
    fn moved(before: &str, direction: Direction, count: usize) -> String {
        let (text, selection) = test::print(before);
        let mut rope = Rope::from(text);
        let ending = if before.contains('\r') { "\r\n" } else { "\n" };
        let Some(moved) = move_lines(
            &rope,
            &selection,
            direction,
            count,
            ClosedFolds::NONE,
            ending,
        ) else {
            return "none".into();
        };
        assert!(moved.transaction.apply(&mut rope));
        test::plain(rope.slice(..), moved.transaction.selection().unwrap())
    }

    fn down(before: &str, count: usize) -> String {
        moved(before, Direction::Forward, count)
    }

    fn up(before: &str, count: usize) -> String {
        moved(before, Direction::Backward, count)
    }

    #[test]
    fn a_line_moves_down_and_up() {
        assert_eq!(down("a#[b|]#\nc\nd\n", 1), "c\na#[b|]#\nd\n");
        assert_eq!(up("c\nd\na#[b|]#\n", 1), "c\na#[b|]#\nd\n");
        assert_eq!(down("a#[b|]#\nc\nd\n", 9), "c\nd\na#[b|]#\n");
        assert_eq!(up("c\nd\na#[b|]#\n", 9), "a#[b|]#\nc\nd\n");
    }

    #[test]
    fn lines_stop_at_the_ends() {
        assert_eq!(up("#[a|]#\nb\n", 1), "none");
        assert_eq!(down("a\n#[b|]#\n", 1), "none");
        assert_eq!(down("#[|]#", 1), "none");
        assert_eq!(up("a\n#[|]#", 1), "none", "after the last line");
    }

    #[test]
    fn a_selection_moves_all_its_lines() {
        assert_eq!(down("x#[a\nb|]#y\nc\nd\n", 1), "c\nx#[a\nb|]#y\nd\n");
        assert_eq!(up("c\nx#[|a\nb]#y\nd\n", 1), "x#[|a\nb]#y\nc\nd\n");
        assert_eq!(down("#[a\n|]#b\nc\n", 1), "b\n#[a\n|]#c\n");
    }

    #[test]
    fn several_selections_keep_their_distance_until_one_stops() {
        assert_eq!(
            down("#[a|]#\nb\n#(c|)#\nd\ne\n", 1),
            "b\n#[a|]#\nd\n#(c|)#\ne\n"
        );
        assert_eq!(down("#[a|]#\nb\n#(c|)#\nd\n", 2), "b\nd\n#[a|]#\n#(c|)#\n");
        assert_eq!(up("a\n#[b|]#\n#(c|)#\n", 1), "#[b|]#\n#(c|)#\na\n");
        assert_eq!(up("#[a|]#\nb\n#(c|)#\n", 1), "#[a|]#\n#(c|)#\nb\n");
        // Two on one line.
        assert_eq!(down("#[a|]#b#(c|)#\nd\n", 1), "d\n#[a|]#b#(c|)#\n");
    }

    #[test]
    fn a_last_line_without_an_ending_gets_one() {
        assert_eq!(down("#[a|]#\nb", 1), "b\n#[a|]#");
        assert_eq!(up("a\nc\n#[b|]#", 1), "a\n#[b|]#\nc");
        assert_eq!(up("a\nc\n#[b|]#", 2), "#[b|]#\na\nc");
        assert_eq!(up("a\r\n#[b|]#", 1), "#[b|]#\r\na");
        assert_eq!(down("#[a|]#\r\nb\r\nc", 2), "b\r\nc\r\n#[a|]#");
        assert_eq!(up("a\nb#[|]#", 1), "b#[|]#\na");
        assert_eq!(down("#[a\n|]#b", 1), "b\n#[a|]#");
    }

    #[test]
    fn a_closed_fold_moves_as_one_line() {
        let text = Rope::from("a\nb\n  c\n  d\ne\n");
        let mut folds = ClosedFolds::default();
        folds.close(
            text.slice(..),
            [FoldRange {
                header: 1,
                last_hidden: 3,
                last: 3,
            }],
        );
        let result = |cursor: usize, direction| {
            let mut text = text.clone();
            let selection = Selection::point(cursor);
            let moved = move_lines(&text, &selection, direction, 1, &folds, "\n").unwrap();
            moved.transaction.apply(&mut text);
            (text.to_string(), moved.new_line(1))
        };
        assert_eq!(
            result(0, Direction::Forward),
            ("b\n  c\n  d\na\ne\n".into(), 0)
        );
        assert_eq!(
            result(2, Direction::Forward),
            ("a\ne\nb\n  c\n  d\n".into(), 2)
        );
        assert_eq!(
            result(12, Direction::Backward),
            ("a\ne\nb\n  c\n  d\n".into(), 2)
        );
    }

    #[test]
    fn wide_characters_and_blank_lines_move() {
        assert_eq!(down("#[日|]#本\n\nx\n", 1), "\n#[日|]#本\nx\n");
        assert_eq!(up("é\n#[\n|]#x\n", 1), "#[\n|]#é\nx\n");
    }
}
