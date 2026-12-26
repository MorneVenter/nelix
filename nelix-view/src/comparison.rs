//! Two views beside each other that show what changed in a text.
//!
//! The left one shows an old text, which can't be edited. The right one is usually the view of the
//! file itself. [`Editor::update_comparison`] keeps them in step before they are drawn.

use nelix_core::{
    Rope, Selection, char_idx_at_visual_offset,
    folding::FoldRange,
    side_by_side,
    side_by_side::{Change, Side},
    visual_offset_from_anchor, visual_offset_from_block,
};
use nelix_vcs::DiffHandle;

use crate::{
    Document, DocumentId, Editor, View, ViewId, editor::Action, tree::Direction, view::ViewPosition,
};

/// Below this width, there is no room for two sides.
const MIN_WIDTH: u16 = 100;

/// The two texts to compare.
pub struct Versions {
    pub old: Rope,
    /// What the old text is, such as "main.rs (last commit)".
    pub old_title: String,
    pub new: NewText,
}

pub enum NewText {
    /// The text of the current document, with later edits.
    Document,
    /// Another old text, with what it is.
    Fixed(Rope, String),
}

const LEFT: usize = 0;
const RIGHT: usize = 1;

#[derive(Debug, Clone, Copy)]
struct Pane {
    view: ViewId,
    doc: DocumentId,
}

pub struct Comparison {
    panes: [Pane; 2],
    diff: DiffHandle,
    /// The last known changes.
    changes: Vec<Change>,
    /// The document to go back to, if the right side isn't the file itself.
    file: Option<DocumentId>,
    /// The state of both sides after the last update, to find out which one changed.
    folds: [Vec<FoldRange>; 2],
    positions: [Option<ViewPosition>; 2],
    layout: Option<Layout>,
}

/// Everything that the blank rows depend on.
#[derive(PartialEq)]
struct Layout {
    changes: Vec<Change>,
    versions: [i32; 2],
    widths: [u16; 2],
    folds: [Vec<FoldRange>; 2],
    /// The lines that text is shown below, with their heights.
    annotated: [Vec<(usize, usize)>; 2],
}

/// How a view takes part in the comparison.
pub struct ComparedSide<'a> {
    pub is_old: bool,
    pub changes: &'a [Change],
}

impl ComparedSide<'_> {
    /// The changed lines on this side and the other.
    pub fn lines(change: &Change, is_old: bool) -> [std::ops::Range<usize>; 2] {
        let [old, new] = change.clone();
        if is_old { [old, new] } else { [new, old] }
    }
}

impl Comparison {
    pub fn side(&self, view: ViewId) -> Option<ComparedSide<'_>> {
        let index = self.panes.iter().position(|pane| pane.view == view)?;
        Some(ComparedSide {
            is_old: index == LEFT,
            changes: &self.changes,
        })
    }

    /// The document on the other side of a view.
    pub fn other_document(&self, view: ViewId) -> Option<DocumentId> {
        let index = self.panes.iter().position(|pane| pane.view == view)?;
        Some(self.panes[1 - index].doc)
    }

    fn load_changes(&mut self) {
        let diff = self.diff.load();
        if !diff.is_ready() {
            return;
        }
        self.changes = (0..diff.len())
            .map(|index| to_change(&diff.nth_hunk(index)))
            .collect();
    }
}

fn to_change(hunk: &nelix_vcs::Hunk) -> Change {
    let lines = |lines: &std::ops::Range<u32>| lines.start as usize..lines.end as usize;
    [lines(&hunk.before), lines(&hunk.after)]
}

impl Editor {
    /// Whether the current view has room for two sides.
    pub fn can_compare_side_by_side(&self) -> bool {
        self.tree.get(self.tree.focus).area.width >= MIN_WIDTH
    }

    /// Shows what changed between two versions of the current file. This ends the last comparison.
    pub fn compare(&mut self, versions: Versions) {
        self.end_comparison();
        let Versions {
            old,
            old_title,
            new,
        } = versions;
        let file = self.tree.get(self.tree.focus).doc;
        let like = &self.documents[&file];
        let old_doc = like.other_version(old.clone(), old_title);
        let new_doc = match new {
            NewText::Document => None,
            NewText::Fixed(text, title) => Some(like.other_version(text, title)),
        };
        let file = new_doc.is_some().then_some(file);
        if let Some(doc) = new_doc {
            self.new_file_from_document(Action::Replace, doc);
        }

        let right = self.tree.focus;
        let right = Pane {
            view: right,
            doc: self.tree.get(right).doc,
        };
        let new = self.documents[&right.doc].text().clone();
        let hunks = nelix_vcs::partial::line_hunks(&old, &new).unwrap_or_default();
        let changes: Vec<_> = hunks.iter().map(to_change).collect();

        let doc = self.new_file_from_document(Action::VerticalSplit, old_doc);
        let left = Pane {
            view: self.tree.focus,
            doc,
        };
        self.swap_split_in_direction(Direction::Left);
        self.focus(right.view);

        let diff = DiffHandle::new(old.clone(), new.clone());
        let mut inverted = diff.clone();
        inverted.invert();
        let len_lines = [old.len_lines(), new.len_lines()];
        let parts = side_by_side::unchanged_parts(&changes, len_lines);
        for (side, pane) in [left, right].into_iter().enumerate() {
            let doc = doc_mut!(self, &pane.doc);
            doc.set_compared_diff(Some(match side {
                LEFT => inverted.clone(),
                _ => diff.clone(),
            }));
            doc.open_all_folds(pane.view);
            let folds = parts.iter().map(|part| fold(&part[side]));
            doc.close_folds(pane.view, folds);
        }

        // Start with the change at the cursor, or the next one.
        let doc = doc_mut!(self, &right.doc);
        let text = doc.text().slice(..);
        let line = doc.selection(right.view).primary().cursor_line(text);
        let next = changes.partition_point(|change| change[RIGHT].end <= line);
        let change = changes.get(next).or(changes.last());
        if let Some(change) = change
            && !change[RIGHT].contains(&line)
        {
            let start = text.line_to_char(change[RIGHT].start.min(text.len_lines() - 1));
            doc.set_selection(right.view, Selection::point(start));
        }

        self.comparison = Some(Comparison {
            panes: [left, right],
            diff,
            changes,
            file,
            folds: Default::default(),
            positions: [None; 2],
            layout: None,
        });
        self.update_comparison();
        let view = self.tree.get(right.view);
        crate::align_view(doc_mut!(self, &right.doc), view, crate::Align::Center);
        self.update_comparison();
    }

    /// Goes back to one view that shows the file. Returns whether there was a comparison.
    pub fn end_comparison(&mut self) -> bool {
        let Some(comparison) = self.comparison.take() else {
            return false;
        };
        let [left, right] = comparison.panes;
        for pane in comparison.panes {
            let Some(doc) = self.documents.get_mut(&pane.doc) else {
                continue;
            };
            doc.set_compared_diff(None);
            if self.tree.contains(pane.view) {
                doc.set_filler(pane.view, Default::default());
                doc.open_all_folds(pane.view);
            }
        }
        let shows = |editor: &Self, pane: Pane| {
            let view = editor.tree.try_get(pane.view);
            view.is_some_and(|view| view.doc == pane.doc)
        };
        let file = comparison.file.unwrap_or(right.doc);
        if shows(self, left) {
            if self.tree.contains(right.view) {
                if self.tree.focus == left.view {
                    self.focus(right.view);
                }
                self.close(left.view);
            } else {
                // The right side was closed, so this one shows the file now.
                self.show_in(left.view, file);
            }
        }
        if comparison.file.is_some() && shows(self, right) {
            self.show_in(right.view, file);
        }
        let old_docs = [Some(left.doc), comparison.file.map(|_| right.doc)];
        for doc in old_docs.into_iter().flatten() {
            let is_shown = self.tree.views().any(|(view, _)| view.doc == doc);
            if !is_shown && self.documents.contains_key(&doc) {
                // There is nothing to save, so this can't fail.
                let _ = self.close_document(doc, true);
            }
        }
        true
    }

    fn show_in(&mut self, view: ViewId, doc: DocumentId) {
        if self.documents.contains_key(&doc) {
            self.focus(view);
            self.switch(doc, Action::Replace);
        }
    }

    /// Takes back edits of old texts. Returns whether there were any.
    fn restore_fixed_texts(&mut self) -> bool {
        let mut was_edited = false;
        for (view, _) in self.tree.views_mut() {
            if let Some(doc) = self.documents.get_mut(&view.doc) {
                was_edited |= doc.restore_fixed_text(view);
            }
        }
        was_edited
    }

    /// Lines up both sides again after anything changed, and scrolls the one that wasn't used.
    pub fn update_comparison(&mut self) {
        if self.tree.is_empty() {
            return;
        }
        if self.restore_fixed_texts() {
            self.set_error("This is an old version, which can't be edited");
        }
        let Some(comparison) = &self.comparison else {
            return;
        };
        let is_shown = |pane: &Pane| {
            let view = self.tree.try_get(pane.view);
            view.is_some_and(|view| view.doc == pane.doc) && self.documents.contains_key(&pane.doc)
        };
        if !comparison.panes.iter().all(is_shown) {
            self.end_comparison();
            return;
        }
        let Some(mut comparison) = self.comparison.take() else {
            return;
        };
        comparison.load_changes();
        self.fold_both(&mut comparison);
        if self.line_up(&mut comparison) {
            let focus = self.tree.focus;
            if comparison.panes.iter().any(|pane| pane.view == focus) {
                self.ensure_cursor_in_view(focus);
            }
        }
        self.scroll_both(&mut comparison);
        self.comparison = Some(comparison);
    }

    fn pane(&self, pane: Pane) -> (&View, &Document) {
        (self.tree.get(pane.view), &self.documents[&pane.doc])
    }

    /// The side that was changed since the last update, or the focused one if both were.
    fn leading_side(&self, panes: [Pane; 2], is_changed: [bool; 2]) -> usize {
        match is_changed {
            [true, false] => LEFT,
            [false, true] => RIGHT,
            _ if panes[LEFT].view == self.tree.focus => LEFT,
            _ => RIGHT,
        }
    }

    /// Opens and closes the same folds on both sides.
    fn fold_both(&mut self, comparison: &mut Comparison) {
        let folds = comparison.panes.map(|pane| self.folds_of(pane));
        if folds == comparison.folds {
            return;
        }
        let is_changed = [LEFT, RIGHT].map(|side| folds[side] != comparison.folds[side]);
        let side = self.leading_side(comparison.panes, is_changed);
        let other = comparison.panes[1 - side];
        let map = |line| side_by_side::same_line(&comparison.changes, side, line);
        let mapped: Vec<_> = folds[side]
            .iter()
            .filter_map(|fold| {
                let (header, last) = (map(fold.header)?, map(fold.last_hidden)?);
                Some(self::fold(&(header..last + 1)))
            })
            .collect();
        if mapped != folds[1 - side] {
            let doc = doc_mut!(self, &other.doc);
            let len_lines = doc.text().len_lines();
            doc.open_all_folds(other.view);
            let is_inside = |fold: &FoldRange| fold.last < len_lines;
            doc.close_folds(other.view, mapped.into_iter().filter(is_inside));
        }
        comparison.folds = comparison.panes.map(|pane| self.folds_of(pane));
    }

    fn folds_of(&self, pane: Pane) -> Vec<FoldRange> {
        let doc = &self.documents[&pane.doc];
        doc.closed_folds(pane.view).ranges(doc.text().slice(..))
    }

    /// Puts blank rows where one side needs fewer. Returns whether that changed.
    fn line_up(&mut self, comparison: &mut Comparison) -> bool {
        let sides = comparison.panes.map(|pane| self.pane(pane));
        let layout = Layout {
            changes: comparison.changes.clone(),
            versions: sides.map(|(_, doc)| doc.version()),
            widths: sides.map(|(view, doc)| view.inner_width(doc)),
            folds: comparison.folds.clone(),
            annotated: sides.map(|(view, doc)| annotated_lines(view, doc)),
        };
        if comparison.layout.as_ref() == Some(&layout) {
            return false;
        }
        let tall_lines = [LEFT, RIGHT].map(|side| {
            let (view, doc) = sides[side];
            with_wrapped_lines(view, doc, &layout.annotated[side])
        });
        let [left, right] = [LEFT, RIGHT].map(|side| {
            let (view, doc) = sides[side];
            let folds = doc.closed_folds(view.id);
            Side::new(doc.text().slice(..), folds, &tall_lines[side])
        });
        let fillers = side_by_side::line_up([&left, &right], layout.changes.iter().cloned());
        for (pane, filler) in comparison.panes.into_iter().zip(fillers) {
            doc_mut!(self, &pane.doc).set_filler(pane.view, filler);
        }
        comparison.layout = Some(layout);
        true
    }

    /// Shows the same rows on both sides.
    fn scroll_both(&mut self, comparison: &mut Comparison) {
        let panes = comparison.panes;
        let positions = panes.map(|pane| Some(self.documents[&pane.doc].view_offset(pane.view)));
        let is_changed = [LEFT, RIGHT].map(|side| positions[side] != comparison.positions[side]);
        let side = self.leading_side(panes, is_changed);
        let (leading, other) = (panes[side], panes[1 - side]);
        let position = self.same_position(comparison, side);
        let line = self.cursor_line(leading);
        let scrolloff = self.config().scrolloff;

        let view = self.tree.get(other.view);
        let doc = doc_mut!(self, &other.doc);
        doc.set_view_offset(other.view, position);
        // Otherwise it would scroll back as soon as this side gets the focus.
        if view.offset_coords_to_in_view(doc, scrolloff).is_some() {
            let line = side_by_side::closest_line(&comparison.changes, side, line);
            let text = doc.text().slice(..);
            let start = text.line_to_char(line.min(text.len_lines() - 1));
            let start = doc.closed_folds(other.view).visible_or_header(start);
            let start = text.line_to_char(text.char_to_line(start));
            let selection = Selection::point(start);
            if *doc.selection(other.view) != selection {
                doc.set_selection(other.view, selection);
            }
        }
        comparison.positions =
            panes.map(|pane| Some(self.documents[&pane.doc].view_offset(pane.view)));
    }

    fn cursor_line(&self, pane: Pane) -> usize {
        let doc = &self.documents[&pane.doc];
        let text = doc.text().slice(..);
        doc.selection(pane.view).primary().cursor_line(text)
    }

    /// Where the other side has to be scrolled to for the same rows as on `side`.
    fn same_position(&self, comparison: &Comparison, side: usize) -> ViewPosition {
        /// More than fits on any screen.
        const MAX_ROWS: usize = usize::MAX / 4;

        let changes = &comparison.changes;
        let (view, doc) = self.pane(comparison.panes[side]);
        let (other_view, other_doc) = self.pane(comparison.panes[1 - side]);
        let (text, other_text) = (doc.text().slice(..), other_doc.text().slice(..));
        let (folds, other_folds) = (
            doc.closed_folds(view.id),
            other_doc.closed_folds(other_view.id),
        );
        let position = doc.view_offset(view.id);
        let anchor = folds.visible_or_header(position.anchor.min(text.len_chars()));
        let anchor_line = text.char_to_line(anchor);

        // Look for a line above that is the same on both sides, because that starts in the same
        // row. If there is none, the first rows are the same.
        let is_visible = |&(line, other): &(usize, usize)| {
            other < other_text.len_lines()
                && !folds.is_hidden(text.line_to_char(line))
                && !other_folds.is_hidden(other_text.line_to_char(other))
        };
        let next = changes.partition_point(|change| change[side].start <= anchor_line);
        let above_changes = changes[..next].iter().rev();
        let candidates = above_changes.filter_map(|change| change[side].start.checked_sub(1));
        let same = std::iter::once(anchor_line)
            .chain(candidates)
            .filter_map(|line| Some((line, side_by_side::same_line(changes, side, line)?)))
            .find(is_visible);

        let format = doc.text_format(view.inner_width(doc), None);
        let annotations = view.text_annotations(doc, None);
        let start = same.map_or(0, |(line, _)| text.line_to_char(line));
        let rows = visual_offset_from_anchor(
            text,
            start,
            position.anchor,
            &format,
            &annotations,
            MAX_ROWS,
        )
        .map_or(0, |(position, _)| position.row);
        // At the first line, both count from the first row, which can be a blank one.
        let rows = rows - annotations.rows_above_anchor(position.anchor).min(rows);
        let rows = rows + position.vertical_offset;

        let format = other_doc.text_format(other_view.inner_width(other_doc), None);
        let annotations = other_view.text_annotations(other_doc, None);
        let start = same.map_or(0, |(_, line)| other_text.line_to_char(line));
        let offset = rows as isize - annotations.rows_above_anchor(start) as isize;
        let (anchor, mut vertical_offset) =
            char_idx_at_visual_offset(other_text, start, offset, 0, &format, &annotations);
        if anchor == other_text.len_chars() && vertical_offset == 0 {
            // The text ends before that row.
            let end = visual_offset_from_block(other_text, start, anchor, &format, &annotations);
            vertical_offset = (rows).saturating_sub(end.0.row);
        }
        ViewPosition {
            anchor,
            vertical_offset,
            horizontal_offset: position.horizontal_offset,
        }
    }
}

fn fold(lines: &std::ops::Range<usize>) -> FoldRange {
    let last = lines.end.saturating_sub(1).max(lines.start);
    FoldRange {
        header: lines.start,
        last_hidden: last,
        last,
    }
}

/// The lines with something in or below them that isn't part of the text, and their heights.
fn annotated_lines(view: &View, doc: &Document) -> Vec<(usize, usize)> {
    let text = doc.text().slice(..);
    let format = doc.text_format(view.inner_width(doc), None);
    let diagnostics = doc.diagnostics().iter().map(|it| it.range.start);
    let hints = doc
        .inlay_hints(view.id)
        .filter(|_| format.soft_wrap)
        .into_iter()
        .flat_map(|hints| hints.positions());
    let mut lines: Vec<_> = diagnostics
        .chain(hints)
        .map(|position| text.char_to_line(position.min(text.len_chars())))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    let annotations = view.unfolded_annotations(doc);
    let height = |line| view.line_height(text, line, &format, &annotations);
    lines.into_iter().map(|line| (line, height(line))).collect()
}

/// Adds the lines that are wrapped.
fn with_wrapped_lines(
    view: &View,
    doc: &Document,
    annotated: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let text = doc.text().slice(..);
    let format = doc.text_format(view.inner_width(doc), None);
    let mut lines = annotated.to_vec();
    if format.soft_wrap {
        let annotations = view.unfolded_annotations(doc);
        let width = usize::from(format.viewport_width);
        for (index, line) in text.lines().enumerate() {
            // No character takes more columns than bytes, apart from tabs.
            let is_short = line.len_bytes() < width
                && (line.len_bytes() * usize::from(format.tab_width) < width
                    || !line.chars().any(|ch| ch == '\t'));
            if !is_short {
                let height = view.line_height(text, index, &format, &annotations);
                lines.push((index, height));
            }
        }
        lines.sort_unstable();
        lines.dedup();
    }
    lines
}
