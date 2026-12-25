//! Selecting whole lines.

use super::*;

pub(super) enum Extend {
    Above,
    Below,
}

pub(super) fn extend_line(cx: &mut Context) {
    let (view, doc) = current_ref!(cx.editor);
    let extend = match doc.selection(view.id).primary().direction() {
        Direction::Forward => Extend::Below,
        Direction::Backward => Extend::Above,
    };
    extend_line_impl(cx, extend);
}

pub(super) fn extend_line_below(cx: &mut Context) {
    extend_line_impl(cx, Extend::Below);
}

pub(super) fn extend_line_above(cx: &mut Context) {
    extend_line_impl(cx, Extend::Above);
}

/// The visible line that is `count` lines from `line`. A closed fold counts as one line.
fn lines_away(
    doc: &Document,
    view: &View,
    line: usize,
    direction: Direction,
    count: usize,
) -> usize {
    doc.closed_folds(view.id)
        .step_lines(doc.text().slice(..), line, direction, count)
}

fn extend_line_impl(cx: &mut Context, extend: Extend) {
    let count = cx.count();
    let (view, doc) = current!(cx.editor);

    let text = doc.text();
    let above = |line, count| lines_away(doc, view, line, Direction::Backward, count);
    // The start of the line below.
    let below = |line, count| {
        let line = lines_away(doc, view, line, Direction::Forward, count);
        text.line_to_char((line + 1).min(text.len_lines()))
    };
    let selection = doc.selection(view.id).clone().transform(|range| {
        let (start_line, end_line) = range.line_range(text.slice(..));

        let start = text.line_to_char(start_line);
        let end = text.line_to_char(
            (end_line + 1) // newline of end_line
                .min(text.len_lines()),
        );

        // extend to previous/next line if current line is selected
        let (anchor, head) = if range.from() == start && range.to() == end {
            match extend {
                Extend::Above => (end, text.line_to_char(above(start_line, count))),
                Extend::Below => (start, below(end_line, count)),
            }
        } else {
            match extend {
                Extend::Above => (end, text.line_to_char(above(start_line, count - 1))),
                Extend::Below => (start, below(end_line, count - 1)),
            }
        };

        Range::new(anchor, head)
    });

    doc.set_selection(view.id, selection);
}

pub(super) fn select_line_below(cx: &mut Context) {
    select_line_impl(cx, Extend::Below);
}

pub(super) fn select_line_above(cx: &mut Context) {
    select_line_impl(cx, Extend::Above);
}

fn select_line_impl(cx: &mut Context, extend: Extend) {
    let mut count = cx.count();
    let (view, doc) = current!(cx.editor);
    let text = doc.text();
    let saturating_add = |a: usize, b: usize| (a + b).min(text.len_lines());
    let above = |line, count| lines_away(doc, view, line, Direction::Backward, count);
    let below = |line, count| lines_away(doc, view, line, Direction::Forward, count);
    let selection = doc.selection(view.id).clone().transform(|range| {
        let (start_line, end_line) = range.line_range(text.slice(..));
        let start = text.line_to_char(start_line);
        let end = text.line_to_char(saturating_add(end_line, 1));
        let direction = range.direction();

        // Extending to line bounds is counted as one step
        if range.from() != start || range.to() != end {
            count = count.saturating_sub(1)
        }
        let (anchor_line, head_line) = match (&extend, direction) {
            (Extend::Above, Direction::Forward) => (start_line, above(end_line, count)),
            (Extend::Above, Direction::Backward) => (end_line, above(start_line, count)),
            (Extend::Below, Direction::Forward) => (start_line, below(end_line, count)),
            (Extend::Below, Direction::Backward) => (end_line, below(start_line, count)),
        };
        let (anchor, head) = match anchor_line.cmp(&head_line) {
            Ordering::Less => (
                text.line_to_char(anchor_line),
                text.line_to_char(saturating_add(head_line, 1)),
            ),
            Ordering::Equal => match extend {
                Extend::Above => (
                    text.line_to_char(saturating_add(anchor_line, 1)),
                    text.line_to_char(head_line),
                ),
                Extend::Below => (
                    text.line_to_char(head_line),
                    text.line_to_char(saturating_add(anchor_line, 1)),
                ),
            },

            Ordering::Greater => (
                text.line_to_char(saturating_add(anchor_line, 1)),
                text.line_to_char(head_line),
            ),
        };
        Range::new(anchor, head)
    });

    doc.set_selection(view.id, selection);
}

pub(super) fn extend_to_line_bounds(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);

    doc.set_selection(
        view.id,
        doc.selection(view.id).clone().transform(|range| {
            let text = doc.text();

            let (start_line, end_line) = range.line_range(text.slice(..));
            let start = text.line_to_char(start_line);
            let end = text.line_to_char((end_line + 1).min(text.len_lines()));

            Range::new(start, end).with_direction(range.direction())
        }),
    );
}

pub(super) fn shrink_to_line_bounds(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);

    doc.set_selection(
        view.id,
        doc.selection(view.id).clone().transform(|range| {
            let text = doc.text();

            let (start_line, end_line) = range.line_range(text.slice(..));

            // Do nothing if the selection is within one line to prevent
            // conditional logic for the behavior of this command
            if start_line == end_line {
                return range;
            }

            let mut start = text.line_to_char(start_line);

            // line_to_char gives us the start position of the line, so
            // we need to get the start position of the next line. In
            // the editor, this will correspond to the cursor being on
            // the EOL whitespace character, which is what we want.
            let mut end = text.line_to_char((end_line + 1).min(text.len_lines()));

            if start != range.from() {
                start = text.line_to_char((start_line + 1).min(text.len_lines()));
            }

            if end != range.to() {
                end = text.line_to_char(end_line);
            }

            Range::new(start, end).with_direction(range.direction())
        }),
    );
}
