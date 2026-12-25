use super::*;
use crate::{
    Position, Range as SelectionRange, Rope, Transaction, char_idx_at_visual_offset,
    doc_formatter::{DocumentFormatter, TextFormat},
    text_annotations::{InlineAnnotation, TextAnnotations},
    visual_offset_from_anchor, visual_offset_from_block,
};

const TEXT: &str = "a\nb\n  c\n  d\ne\nf\n";

fn fold(header: usize, last_hidden: usize) -> FoldRange {
    FoldRange {
        header,
        last_hidden,
        last: last_hidden,
    }
}

fn closed(text: &Rope, folds: &[(usize, usize)]) -> ClosedFolds {
    let mut closed = ClosedFolds::default();
    closed.close(
        text.slice(..),
        folds.iter().map(|&(header, last)| fold(header, last)),
    );
    closed
}

/// The folds that are left as header and last hidden line.
fn lines(text: &Rope, folds: &ClosedFolds) -> Vec<(usize, usize)> {
    folds
        .folds
        .iter()
        .map(|fold| (text.char_to_line(fold.start), text.char_to_line(fold.end)))
        .collect()
}

fn shown(text: &Rope, folds: &ClosedFolds, text_fmt: &TextFormat) -> String {
    let mut annotations = TextAnnotations::default();
    annotations.set_folds(folds);
    let formatter =
        DocumentFormatter::new_at_prev_checkpoint(text.slice(..), text_fmt, &annotations, 0);
    let mut row = 0;
    let mut shown = String::new();
    for grapheme in formatter {
        while row < grapheme.visual_pos.row {
            shown.push('|');
            row += 1;
        }
        if !grapheme.source.is_eof() {
            shown.push_str(&grapheme.raw.to_string());
        }
    }
    shown
}

#[test]
fn indentation_folds() {
    let text = Rope::from("a\n  b\n\n    c\n  d\n\ne\n\tf\n");
    let folds = indent_folds(text.slice(..), 0..text.len_lines(), 4);
    assert_eq!(folds, [fold(0, 4), fold(1, 3), fold(6, 7)]);
    // The headers of a part are the same.
    let part = indent_folds(text.slice(..), 1..7, 4);
    assert_eq!(part, [fold(1, 3), fold(6, 7)]);
}

#[test]
fn indentation_folds_of_text_without_any() {
    for text in ["", "\n", "a", "a\nb\n", "\n\n  a\n"] {
        let text = Rope::from(text);
        assert_eq!(indent_folds(text.slice(..), 0..text.len_lines(), 4), []);
    }
}

#[test]
fn innermost_fold_includes_the_header() {
    let folds = [fold(0, 9), fold(2, 5), fold(7, 8)];
    assert_eq!(innermost_fold(&folds, 1), Some(folds[0]));
    assert_eq!(innermost_fold(&folds, 2), Some(folds[1]));
    assert_eq!(innermost_fold(&folds, 6), Some(folds[0]));
    assert_eq!(innermost_fold(&folds, 10), None);
}

#[test]
fn hidden_lines_are_not_laid_out() {
    let text = Rope::from(TEXT);
    let folds = closed(&text, &[(1, 3)]);
    for soft_wrap in [false, true] {
        let text_fmt = TextFormat {
            soft_wrap,
            ..TextFormat::default()
        };
        assert_eq!(shown(&text, &folds, &text_fmt), "a |b |e |f |");
    }
}

#[test]
fn hidden_end_of_text() {
    let text = Rope::from("a\n  b\n  c");
    let folds = closed(&text, &[(0, 2)]);
    assert_eq!(shown(&text, &folds, &TextFormat::default()), "a ");
    let mut annotations = TextAnnotations::default();
    annotations.set_folds(&folds);
    let text_fmt = TextFormat::default();
    let below = char_idx_at_visual_offset(text.slice(..), 0, 5, 0, &text_fmt, &annotations);
    assert_eq!(below, (1, 0));
}

#[test]
fn crlf() {
    let text = Rope::from("a\r\nb\r\n  c\r\ne\r\n");
    let folds = closed(&text, &[(1, 2)]);
    assert_eq!(shown(&text, &folds, &TextFormat::default()), "a |b |e |");
    // Selecting the header with its line ending doesn't open it.
    let mut same = folds.clone();
    same.reveal(text.slice(..), &Selection::single(3, 6));
    assert_eq!(same, folds);
    assert!(folds.is_hidden(6));
    assert_eq!(folds.visible_or_below(text.slice(..), 7), 11);
}

#[test]
fn annotations_of_hidden_text_are_skipped() {
    let text = Rope::from(TEXT);
    let folds = closed(&text, &[(1, 3)]);
    let hints = [2, 6, 7, 12, 13].map(|char_idx| InlineAnnotation::new(char_idx, "!"));
    for soft_wrap in [false, true] {
        let text_fmt = TextFormat {
            soft_wrap,
            ..TextFormat::default()
        };
        let mut annotations = TextAnnotations::default();
        annotations
            .add_inline_annotations(&hints, None)
            .set_folds(&folds);
        let row: String =
            DocumentFormatter::new_at_prev_checkpoint(text.slice(..), &text_fmt, &annotations, 0)
                .map(|grapheme| grapheme.raw.to_string())
                .collect();
        assert_eq!(row, "a !b !e! f  ");
    }
}

#[test]
fn positions_around_a_fold() {
    let text = Rope::from(TEXT);
    let slice = text.slice(..);
    let folds = closed(&text, &[(1, 3)]);
    let mut annotations = TextAnnotations::default();
    annotations.set_folds(&folds);
    let text_fmt = TextFormat::default();

    let offset = |pos| visual_offset_from_block(slice, 0, pos, &text_fmt, &annotations).0;
    assert_eq!(offset(2), Position::new(1, 0));
    assert_eq!(offset(12), Position::new(2, 0));
    // Hidden text is at the end of the header.
    assert_eq!(offset(7), Position::new(1, 1));
    assert_eq!(
        visual_offset_from_anchor(slice, 7, 12, &text_fmt, &annotations, 10).map(|it| it.0),
        Ok(Position::new(1, 0))
    );

    let char_at =
        |anchor, row| char_idx_at_visual_offset(slice, anchor, row, 0, &text_fmt, &annotations).0;
    assert_eq!(char_at(0, 2), 12);
    assert_eq!(char_at(12, -1), 2);
    assert_eq!(char_at(14, -3), 0);
    assert_eq!(char_at(7, 1), 12);
}

#[test]
fn stepping_counts_a_fold_as_one_line() {
    let text = Rope::from("0\n1\n2\n3\n4\n5\n6\n7\n");
    let slice = text.slice(..);
    let folds = closed(&text, &[(1, 3), (4, 5)]);
    let down = |line, count| folds.step_lines(slice, line, Direction::Forward, count);
    let up = |line, count| folds.step_lines(slice, line, Direction::Backward, count);
    assert_eq!([0, 1, 2, 3, 4, 99].map(|n| down(0, n)), [0, 1, 4, 6, 7, 8]);
    assert_eq!(down(1, 1), 4);
    assert_eq!(down(6, usize::MAX), 8);
    assert_eq!([0, 1, 2, 3, 4, 99].map(|n| up(7, n)), [7, 6, 4, 1, 0, 0]);
    assert_eq!(up(4, 1), 1);
    assert_eq!(folds.visible_distance(slice, 7, 0), 4);
    assert_eq!(folds.visible_distance(slice, 1, 4), 1);
}

#[test]
fn stepping_stops_at_a_fold_that_ends_the_text() {
    let text = Rope::from("0\n1\n2\n3");
    let folds = closed(&text, &[(1, 3)]);
    let down = |count| folds.step_lines(text.slice(..), 0, Direction::Forward, count);
    assert_eq!([down(1), down(2), down(9)], [1, 1, 1]);
}

#[test]
fn closing_an_outer_fold_keeps_the_inner_one() {
    let text = Rope::from("0\n1\n2\n3\n4\n5\n");
    let mut folds = closed(&text, &[(0, 4), (1, 2)]);
    assert_eq!(folds.hidden_lines_below(text.slice(..), 0), 4);
    assert!(folds.open_at_header(text.slice(..), 0));
    assert_eq!(lines(&text, &folds), [(1, 2)]);
    assert!(!folds.open_at_header(text.slice(..), 0));
}

#[test]
fn selections_open_the_folds_that_hide_their_ends() {
    let text = Rope::from(TEXT);
    let all = [(0, 4), (1, 3)];
    let after = |ranges: &[SelectionRange]| {
        let mut folds = closed(&text, &all);
        folds.reveal(
            text.slice(..),
            &Selection::new(ranges.iter().copied().collect(), 0),
        );
        lines(&text, &folds)
    };
    let range = SelectionRange::new;
    // The header, its line ending, and everything with the line below.
    assert_eq!(after(&[range(0, 0)]), all);
    assert_eq!(after(&[range(1, 2)]), all);
    assert_eq!(after(&[range(0, 15)]), all);
    // In the outer one only, also when the inner one is selected as a whole.
    assert_eq!(after(&[range(0, 14)]), [(1, 3)]);
    assert_eq!(after(&[range(2, 2)]), [(1, 3)]);
    assert_eq!(after(&[range(2, 13)]), [(1, 3)]);
    // In both, by the cursor or the other end.
    assert_eq!(after(&[range(6, 6)]), []);
    assert_eq!(after(&[range(6, 16)]), []);
    assert_eq!(after(&[range(16, 6)]), []);
    assert_eq!(after(&[range(0, 1), range(6, 7)]), []);
}

/// Applies the changes to [`TEXT`] with the fold of line 1 to 3 closed.
fn edited(changes: &[(usize, usize, &str)]) -> Vec<(usize, usize)> {
    let mut text = Rope::from(TEXT);
    let mut folds = closed(&text, &[(1, 3)]);
    let transaction = Transaction::change(
        &text,
        changes
            .iter()
            .map(|&(from, to, insert)| (from, to, Some(insert.into()))),
    );
    assert!(transaction.apply(&mut text));
    folds.map(transaction.changes(), text.slice(..));
    lines(&text, &folds)
}

#[test]
fn folds_follow_edits() {
    // Above, below and between.
    assert_eq!(edited(&[(0, 0, "x\ny\n")]), [(3, 5)]);
    assert_eq!(edited(&[(0, 2, "")]), [(0, 2)]);
    assert_eq!(edited(&[(12, 12, "x\n")]), [(1, 3)]);
    assert_eq!(edited(&[(7, 7, "x\ny")]), [(1, 4)]);
    assert_eq!(
        edited(&[(0, 0, "x\n"), (7, 7, "\n"), (13, 13, "\n")]),
        [(2, 5)]
    );
}

#[test]
fn folds_follow_edits_of_the_header() {
    assert_eq!(edited(&[(2, 3, "x")]), [(1, 3)]);
    assert_eq!(edited(&[(3, 3, "x")]), [(1, 3)]);
    // A line opened above the header, and one below it, which is hidden until the cursor in it
    // opens the fold.
    assert_eq!(edited(&[(1, 1, "\nx")]), [(2, 4)]);
    assert_eq!(edited(&[(3, 3, "\nx")]), [(1, 4)]);
}

#[test]
fn deleting_the_header_opens_the_fold() {
    assert_eq!(edited(&[(2, 4, "")]), []);
    assert_eq!(edited(&[(3, 6, " ")]), []);
}

#[test]
fn folds_follow_edits_of_the_last_line() {
    // Deleted, replaced, extended, and a line opened below.
    assert_eq!(edited(&[(8, 12, "")]), [(1, 2)]);
    assert_eq!(edited(&[(8, 12, "x\n  y\n")]), [(1, 4)]);
    assert_eq!(edited(&[(11, 11, "x")]), [(1, 3)]);
    assert_eq!(edited(&[(11, 11, "\nx")]), [(1, 3)]);
}

#[test]
fn folds_without_hidden_text_are_gone() {
    assert_eq!(edited(&[(4, 12, "")]), []);
    assert_eq!(edited(&[(0, 16, "")]), []);
}

#[test]
fn replacing_whole_lines_keeps_the_fold() {
    assert_eq!(edited(&[(2, 4, "bbb\n")]), [(1, 3)]);
}

#[test]
fn text_added_at_the_end_is_visible() {
    let mut text = Rope::from("a\n  b");
    let mut folds = closed(&text, &[(0, 1)]);
    let end = text.len_chars();
    let transaction = Transaction::change(&text, [(end, end, Some("\nc\n".into()))].into_iter());
    transaction.apply(&mut text);
    folds.map(transaction.changes(), text.slice(..));
    assert_eq!(lines(&text, &folds), [(0, 1)]);
}

#[test]
fn undo_restores_the_position_of_folds() {
    let mut text = Rope::from(TEXT);
    let before = text.clone();
    let mut folds = closed(&text, &[(1, 3)]);
    let expected = folds.clone();
    let transaction = Transaction::change(
        &text,
        [(0, 2, None), (6, 7, Some("x\ny\n".into()))].into_iter(),
    );
    transaction.apply(&mut text);
    folds.map(transaction.changes(), text.slice(..));
    let undo = transaction.invert(&before);
    undo.apply(&mut text);
    folds.map(undo.changes(), text.slice(..));
    assert_eq!(folds, expected);
}
