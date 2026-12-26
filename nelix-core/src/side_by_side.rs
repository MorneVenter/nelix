//! Lining up two texts that are shown beside each other.
//!
//! Every line that is the same on both sides starts in the same row. Where one side needs fewer
//! rows, blank ones fill it up. Lines can be any number of rows high, because of soft wrap, text
//! below a line and folds.

use std::ops::Range;

use crate::{
    Position, Rope, RopeSlice,
    doc_formatter::TextFormat,
    folding::ClosedFolds,
    text_annotations::{LineAnnotation, TextAnnotations},
    visual_offset_from_block,
};

/// Changed lines: those on the left, and those on the right that replace them.
pub type Change = [Range<usize>; 2];

/// The blank rows of one side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filler {
    /// How many rows there are above the first line.
    pub above: usize,
    /// The start of the line below them, and how many rows there are. Sorted by position.
    below: Vec<(usize, usize)>,
}

impl Filler {
    pub fn is_empty(&self) -> bool {
        self.above == 0 && self.below.is_empty()
    }

    /// How many rows are above the line that starts at `char_idx`, if it isn't the first one.
    pub fn rows_before(&self, char_idx: usize) -> usize {
        let index = self.below.binary_search_by_key(&char_idx, |rows| rows.0);
        index.map_or(0, |index| self.below[index].1)
    }

    /// The next line start at or after `char_idx` with blank rows above it.
    pub fn next_after(&self, char_idx: usize) -> Option<usize> {
        let index = self.below.partition_point(|rows| rows.0 < char_idx);
        Some(self.below.get(index)?.0)
    }
}

pub(crate) struct FillerRows<'a>(pub &'a Filler);

impl LineAnnotation for FillerRows<'_> {
    fn insert_virtual_lines(
        &mut self,
        line_end_char_idx: usize,
        _line_end_visual_pos: Position,
        _doc_line: usize,
    ) -> Position {
        Position::new(self.0.rows_before(line_end_char_idx), 0)
    }
}

/// The rows from the start of a line to the next one. `annotations` have no folds and no filler.
pub fn line_height(
    text: RopeSlice,
    line: usize,
    format: &TextFormat,
    annotations: &TextAnnotations,
) -> usize {
    let start = text.line_to_char(line);
    let end = text.line_to_char(line + 1);
    let (position, _) = visual_offset_from_block(text, start, end, format, annotations);
    // The last line has no next one.
    let is_last = line + 1 == text.len_lines();
    (position.row + usize::from(is_last)).max(1)
}

/// The lines of a text that soft wrap makes higher than one row. They are kept, because measuring
/// every line of a large text takes too long to do after each key.
#[derive(Default)]
pub struct WrappedLines {
    text: Rope,
    format: Option<TextFormat>,
    lines: Vec<(usize, usize)>,
}

impl WrappedLines {
    /// The lines and their heights for `text`. Measures only the lines that changed since the last
    /// time.
    pub fn update(&mut self, text: &Rope, format: &TextFormat) -> &[(usize, usize)] {
        if !format.soft_wrap {
            *self = Self::default();
            return &self.lines;
        }
        if self.format.as_ref() != Some(format) {
            self.format = Some(format.clone());
            self.lines = wrapped_lines(text.slice(..), 0..text.len_lines(), format);
        } else if !self.text.is_instance(text) {
            let [old, new] = changed_lines(&self.text, text);
            let below = self.lines.partition_point(|&(line, _)| line < old.end);
            let below = self.lines.split_off(below);
            let above = self.lines.partition_point(|&(line, _)| line < old.start);
            self.lines.truncate(above);
            self.lines
                .extend(wrapped_lines(text.slice(..), new.clone(), format));
            let moved = |(line, height)| (line - old.end + new.end, height);
            self.lines.extend(below.into_iter().map(moved));
        }
        self.text = text.clone();
        &self.lines
    }
}

fn wrapped_lines(text: RopeSlice, lines: Range<usize>, format: &TextFormat) -> Vec<(usize, usize)> {
    let width = usize::from(format.viewport_width);
    let annotations = TextAnnotations::default();
    let is_short = |line: RopeSlice| {
        // No character takes more columns than bytes, apart from tabs.
        line.len_bytes() < width
            && (line.len_bytes() * usize::from(format.tab_width) < width
                || !line.chars().any(|ch| ch == '\t'))
    };
    let start = lines.start;
    let texts = text.lines_at(start).take(lines.len());
    texts
        .enumerate()
        .filter(|(_, line)| !is_short(*line))
        .map(|(index, _)| {
            let line = start + index;
            (line, line_height(text, line, format, &annotations))
        })
        .filter(|(_, height)| *height > 1)
        .collect()
}

/// The lines between the ones that two texts have in common at the start and the end.
fn changed_lines(old: &Rope, new: &Rope) -> [Range<usize>; 2] {
    let shorter = old.len_bytes().min(new.len_bytes());
    let above = common_len(
        old.chunks().map(str::as_bytes),
        new.chunks().map(str::as_bytes),
        |a, b| a.iter().zip(b).take_while(|(a, b)| a == b).count(),
        |bytes, len| &bytes[len..],
    );
    let below = common_len(
        chunks_from_end(old),
        chunks_from_end(new),
        |a, b| {
            let pairs = a.iter().rev().zip(b.iter().rev());
            pairs.take_while(|(a, b)| a == b).count()
        },
        |bytes, len| &bytes[..bytes.len() - len],
    );
    let below = below.min(shorter - above);
    [old, new].map(|text| text.byte_to_line(above)..text.byte_to_line(text.len_bytes() - below) + 1)
}

/// The chunks of a text, from the last to the first.
fn chunks_from_end(text: &Rope) -> impl Iterator<Item = &[u8]> {
    let (chunks, ..) = text.chunks_at_byte(text.len_bytes());
    chunks.reversed().map(str::as_bytes)
}

/// How many bytes two texts have in common, counted from the first chunk.
fn common_len<'a>(
    mut a: impl Iterator<Item = &'a [u8]>,
    mut b: impl Iterator<Item = &'a [u8]>,
    common: impl Fn(&[u8], &[u8]) -> usize,
    rest: impl Fn(&'a [u8], usize) -> &'a [u8],
) -> usize {
    let mut len = 0;
    let (mut left, mut right): (&[u8], &[u8]) = (&[], &[]);
    loop {
        while left.is_empty() {
            let Some(chunk) = a.next() else { return len };
            left = chunk;
        }
        while right.is_empty() {
            let Some(chunk) = b.next() else { return len };
            right = chunk;
        }
        let compared = left.len().min(right.len());
        let same = common(left, right);
        len += same;
        if same < compared {
            return len;
        }
        left = rest(left, compared);
        right = rest(right, compared);
    }
}

/// How one of the two texts is laid out.
pub struct Side<'a> {
    text: RopeSlice<'a>,
    folds: &'a ClosedFolds,
    hidden: Vec<Range<usize>>,
    /// The lines that aren't one row high, and how high they are.
    tall_lines: &'a [(usize, usize)],
}

impl<'a> Side<'a> {
    /// `tall_lines` are sorted, and what folds hide doesn't matter to them.
    pub fn new(
        text: RopeSlice<'a>,
        folds: &'a ClosedFolds,
        tall_lines: &'a [(usize, usize)],
    ) -> Self {
        let hidden = folds.hidden_lines(text);
        Self {
            text,
            folds,
            hidden,
            tall_lines,
        }
    }

    fn tall_lines_in(&self, lines: &Range<usize>) -> &'a [(usize, usize)] {
        let start = self.tall_lines.partition_point(|it| it.0 < lines.start);
        let end = self.tall_lines.partition_point(|it| it.0 < lines.end);
        &self.tall_lines[start..end.max(start)]
    }

    fn hidden_in(&self, lines: &Range<usize>) -> impl Iterator<Item = Range<usize>> + '_ {
        let start = self.hidden.partition_point(|it| it.end <= lines.start);
        let lines = lines.clone();
        self.hidden[start..]
            .iter()
            .take_while({
                let end = lines.end;
                move |it| it.start < end
            })
            .map(move |it| it.start.max(lines.start)..it.end.min(lines.end))
    }

    fn height(&self, lines: &Range<usize>) -> usize {
        let hidden: usize = self.hidden_in(lines).map(|it| it.len()).sum();
        let is_visible = |line: usize| self.hidden_in(&(line..line + 1)).next().is_none();
        let tall = self.tall_lines_in(lines).iter();
        let more: usize = tall
            .filter(|(line, _)| is_visible(*line))
            .map(|(_, height)| height.saturating_sub(1))
            .sum();
        lines.len() - hidden + more
    }

    /// The offsets in `lines` where the height may stop being one row for each line.
    fn boundaries(&self, lines: &Range<usize>, found: &mut Vec<usize>) {
        for hidden in self.hidden_in(lines) {
            found.extend([hidden.start - lines.start, hidden.end - lines.start]);
        }
        for (line, _) in self.tall_lines_in(lines) {
            found.extend([line - lines.start, line + 1 - lines.start]);
        }
    }

    /// Adds rows below the last visible line before `line`.
    fn add_rows(&self, filler: &mut Filler, line: usize, rows: usize) {
        let Some(last) = line.checked_sub(1) else {
            filler.above += rows;
            return;
        };
        let last = self.text.line_to_char(last);
        let last = self.text.char_to_line(self.folds.visible_or_header(last));
        let below = self.text.line_to_char(last + 1);
        match filler.below.last_mut() {
            Some((position, count)) if *position == below => *count += rows,
            _ => filler.below.push((below, rows)),
        }
    }
}

/// Finds the blank rows that each side needs. `changes` are the lines that differ, in order.
/// Between them, both sides have the same lines. They may be about slightly older texts.
pub fn line_up(sides: [&Side; 2], changes: impl IntoIterator<Item = Change>) -> [Filler; 2] {
    let mut fillers = [Filler::default(), Filler::default()];
    let mut balance = |lines: [Range<usize>; 2]| {
        let heights = [sides[0].height(&lines[0]), sides[1].height(&lines[1])];
        let lower = usize::from(heights[1] < heights[0]);
        let missing = heights[1 - lower] - heights[lower];
        if missing > 0 {
            sides[lower].add_rows(&mut fillers[lower], lines[lower].end, missing);
        }
    };
    let ends = sides.map(|side| side.text.len_lines());
    let end = ends.map(|end| end..end);
    let mut starts = [0, 0];
    let mut boundaries = Vec::new();
    for change in changes.into_iter().chain([end]) {
        let change = [0, 1].map(|side| {
            let start = change[side].start.clamp(starts[side], ends[side]);
            start..change[side].end.clamp(start, ends[side])
        });
        let len = (change[0].start - starts[0]).min(change[1].start - starts[1]);
        let same = starts.map(|start| start..start + len);
        boundaries.clear();
        for side in [0, 1] {
            sides[side].boundaries(&same[side], &mut boundaries);
        }
        boundaries.sort_unstable();
        let mut last = 0;
        for &boundary in boundaries.iter().chain([&len]) {
            if boundary > last {
                balance(starts.map(|start| start + last..start + boundary));
                last = boundary;
            }
        }
        balance([0, 1].map(|side| starts[side] + len..change[side].end));
        starts = change.map(|lines| lines.end);
    }
    fillers
}

/// The line on the other side of line `line` of side `side`. `None` if it is a changed one.
pub fn same_line(changes: &[Change], side: usize, line: usize) -> Option<usize> {
    let next = changes.partition_point(|change| change[side].end <= line);
    if changes
        .get(next)
        .is_some_and(|change| change[side].contains(&line))
    {
        return None;
    }
    let (from, to) = next.checked_sub(1).map_or((0, 0), |last| {
        (changes[last][side].end, changes[last][1 - side].end)
    });
    Some(to + (line - from))
}

/// The line on the other side that is closest to line `line` of side `side`.
pub fn closest_line(changes: &[Change], side: usize, line: usize) -> usize {
    same_line(changes, side, line).unwrap_or_else(|| {
        let next = changes.partition_point(|change| change[side].end <= line);
        let change = &changes[next];
        let last = change[1 - side].end.saturating_sub(1);
        (change[1 - side].start + line - change[side].start).min(last.max(change[1 - side].start))
    })
}

/// The unchanged lines that are far enough from any change to leave them out, on both sides. The
/// first line of each range stays visible.
pub fn unchanged_parts(changes: &[Change], len_lines: [usize; 2]) -> Vec<[Range<usize>; 2]> {
    /// The lines that stay visible around a change.
    const CONTEXT: usize = 3;
    /// Hiding fewer lines isn't worth a line that says so.
    const MIN_HIDDEN: usize = 3;

    let mut parts = Vec::new();
    let mut starts = [0, 0];
    let end = len_lines.map(|end| end..end);
    for (index, change) in changes.iter().chain([&end]).enumerate() {
        let len = (change[0].start.saturating_sub(starts[0]))
            .min(change[1].start.saturating_sub(starts[1]));
        let before = if index == 0 { 0 } else { CONTEXT };
        let after = if index == changes.len() { 0 } else { CONTEXT };
        if len > before + after + MIN_HIDDEN {
            parts.push(starts.map(|start| start + before..start + len - after));
        }
        starts = [change[0].end, change[1].end];
    }
    parts
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{
        Rope,
        doc_formatter::{DocumentFormatter, TextFormat},
        folding::FoldRange,
        text_annotations::TextAnnotations,
    };

    fn change(left: Range<usize>, right: Range<usize>) -> Change {
        [left, right]
    }

    fn fold(header: usize, last: usize) -> FoldRange {
        FoldRange {
            header,
            last_hidden: last,
            last,
        }
    }

    /// The first row of each visible line.
    fn rows(text: &Rope, folds: &ClosedFolds, filler: &Filler) -> Vec<(usize, usize)> {
        let mut annotations = TextAnnotations::default();
        annotations.set_folds(folds).add_filler(filler);
        let format = TextFormat::default();
        let formatter =
            DocumentFormatter::new_at_prev_checkpoint(text.slice(..), &format, &annotations, 0);
        let mut rows: Vec<_> = formatter
            .map(|grapheme| (grapheme.line_idx, grapheme.visual_pos.row))
            .collect();
        rows.dedup();
        rows
    }

    #[test]
    fn only_edited_lines_are_measured_again() {
        let format = TextFormat {
            soft_wrap: true,
            viewport_width: 10,
            ..TextFormat::default()
        };
        let long = "word word word word\n";
        let texts = [
            String::new(),
            long.into(),
            format!("a\n{long}b\n{long}"),
            format!("a\n{long}{long}b\n{long}"),
            format!("a\r\n{long}new\n{long}b\n{long}no end, but long"),
            format!("{long}b\n{long}no end, but long"),
            "å\nä\n".into(),
            "å\nö\n".into(),
            long.repeat(200),
            format!(
                "{}{}",
                long.repeat(90),
                "word word word words\n".repeat(110)
            ),
            format!("{}{long}", "\t\t\tx\n".repeat(3)),
        ];
        for from in &texts {
            for to in &texts {
                let mut wrapped = WrappedLines::default();
                wrapped.update(&Rope::from(from.as_str()), &format);
                let to = Rope::from(to.as_str());
                let expected = wrapped_lines(to.slice(..), 0..to.len_lines(), &format);
                assert_eq!(wrapped.update(&to, &format), expected, "{from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn unchanged_lines_are_in_the_same_row() {
        let left = Rope::from("same\nold 1\nold 2\nold 3\nsame\nsame\n");
        let right = Rope::from("new\nsame\nnew 1\nsame\nnew 2\nsame\n");
        let changes = [change(0..0, 0..1), change(1..4, 2..3), change(5..5, 4..5)];
        let none = ClosedFolds::NONE;
        let sides = [&left, &right].map(|text| Side::new(text.slice(..), none, &[]));
        let [a, b] = line_up([&sides[0], &sides[1]], changes);
        assert_eq!(
            rows(&left, none, &a),
            [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 7), (6, 8)]
        );
        assert_eq!(
            rows(&right, none, &b),
            [(0, 0), (1, 1), (2, 2), (3, 5), (4, 6), (5, 7), (6, 8)]
        );
    }

    #[test]
    fn tall_and_hidden_lines_are_evened_out() {
        let text = Rope::from("0\n1\n2\n3\n4\n5\n");
        let mut folds = ClosedFolds::default();
        folds.close(text.slice(..), [fold(1, 3)]);
        let left = Side::new(text.slice(..), &folds, &[(2, 7), (4, 2)]);
        let right = Side::new(text.slice(..), ClosedFolds::NONE, &[(0, 3)]);
        let [a, b] = line_up([&left, &right], []);
        // Two rows below line 0, and two for the lines that are hidden only here.
        assert_eq!(a.below, [(2, 2), (4, 2)]);
        assert_eq!(b.below, [(10, 1)]);
    }

    #[test]
    fn a_change_that_is_out_of_date_does_no_harm() {
        let text = Rope::from("a\n");
        let side = Side::new(text.slice(..), ClosedFolds::NONE, &[]);
        let changes = [change(0..1, 5..9), change(1..7, 2..3)];
        line_up([&side, &side], changes);
        let empty = Rope::new();
        let side = Side::new(empty.slice(..), ClosedFolds::NONE, &[]);
        assert!(line_up([&side, &side], []).iter().all(Filler::is_empty));
    }

    #[test]
    fn finds_the_line_on_the_other_side() {
        let changes = [change(2..4, 2..3), change(10..10, 9..20)];
        assert_eq!(same_line(&changes, 0, 1), Some(1));
        assert_eq!(same_line(&changes, 0, 2), None);
        assert_eq!(same_line(&changes, 0, 4), Some(3));
        assert_eq!(same_line(&changes, 1, 12), None);
        assert_eq!(same_line(&changes, 1, 20), Some(10));
        assert_eq!(closest_line(&changes, 0, 3), 2);
        assert_eq!(closest_line(&changes, 1, 12), 10);
    }

    #[test]
    fn context_stays_around_changes() {
        let changes = [change(20..21, 20..22), change(27..27, 28..29)];
        let parts = unchanged_parts(&changes, [40, 42]);
        assert_eq!(parts, [[0..17, 0..17], [30..40, 32..42]]);
    }
}
