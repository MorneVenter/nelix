//! The folds of a document, which are closed separately in each view.

use std::ops::Range;

use nelix_core::{
    ChangeSet, Range as SelectionRange,
    folding::{self, ClosedFolds, FoldRange},
    movement::Direction,
};
use nelix_stdx::rope::RopeSliceExt as _;

use super::Document;
use crate::ViewId;

/// The closed folds of a view at some moment, to go back to after a preview.
#[derive(Debug, Clone)]
pub struct FoldsSnapshot {
    folds: ClosedFolds,
    version: i32,
}

impl Document {
    /// What can fold in the current text. Waits for it to be parsed, like [`Self::syntax`].
    pub fn find_folds(&self) -> Vec<FoldRange> {
        let text = self.text.slice(..);
        folding::find_folds(
            text,
            self.syntax(),
            &self.syn_loader.load(),
            0..text.len_lines(),
            self.tab_width(),
        )
    }

    /// The lines among the `height` ones shown from `first_line` on that can fold or are folded.
    /// This is quick enough for drawing, so it can be about slightly older text.
    pub fn visible_fold_headers(
        &self,
        view_id: ViewId,
        first_line: usize,
        height: usize,
    ) -> Vec<usize> {
        /// Up to this many hidden lines, looking for folds in them too is faster than starting
        /// again after them.
        const MAX_GAP: usize = 500;

        let text = self.text.slice(..);
        let folds = self.closed_folds(view_id);
        let recent = self.recent_syntax();
        let loader = self.syn_loader.load();

        let mut parts: Vec<Range<usize>> = Vec::new();
        let mut line = first_line;
        for _ in 0..height {
            match parts.last_mut() {
                Some(part) if line - part.end <= MAX_GAP => part.end = line + 1,
                _ => parts.push(line..line + 1),
            }
            let next = folds.step_lines(text, line, Direction::Forward, 1);
            if next == line {
                break;
            }
            line = next;
        }

        let mut headers = Vec::new();
        for part in parts {
            let Some(recent) = &recent else {
                let folds = folding::find_folds(text, None, &loader, part, self.tab_width());
                headers.extend(folds.iter().map(|fold| fold.header));
                continue;
            };
            let tree_text = recent.text(text);
            let to_tree = |line| tree_text.char_to_line(recent.to_tree(text.line_to_char(line)));
            let part = to_tree(part.start)..to_tree(part.end - 1) + 1;
            let folds = folding::find_folds(
                tree_text,
                Some(recent.syntax),
                &loader,
                part,
                self.tab_width(),
            );
            headers.extend(folds.iter().map(|fold| {
                let start = recent.to_current(tree_text.line_to_char(fold.header));
                text.char_to_line(start.min(text.len_chars()))
            }));
        }
        headers
    }

    pub fn closed_folds(&self, view_id: ViewId) -> &ClosedFolds {
        self.folds.get(&view_id).unwrap_or(ClosedFolds::NONE)
    }

    /// Closes folds of the current text. Cursors that this would hide move to the header.
    pub fn close_folds(&mut self, view_id: ViewId, folds: impl IntoIterator<Item = FoldRange>) {
        let text = self.text.slice(..);
        let closed = self.folds.entry(view_id).or_default();
        closed.close(text, folds);

        let to_header = |char_idx| {
            let line = text.char_to_line(closed.visible_or_header(char_idx));
            let indent = text.line(line).first_non_whitespace_char().unwrap_or(0);
            text.line_to_char(line) + indent
        };
        let selection = self.selections[&view_id].clone().transform(|range| {
            let mut revealed = closed.clone();
            revealed.reveal(text, &range.into());
            if revealed == *closed {
                range
            } else {
                SelectionRange::point(to_header(range.cursor(text)))
            }
        });
        if let Some(view_data) = self.view_data.get_mut(&view_id) {
            let position = &mut view_data.view_position;
            if closed.is_hidden(position.anchor) {
                position.anchor = text.line_to_char(text.char_to_line(to_header(position.anchor)));
                position.vertical_offset = 0;
            }
        }
        if selection != self.selections[&view_id] {
            self.set_selection(view_id, selection);
        }
    }

    /// Opens the fold with the header `line`. Returns whether there is one.
    pub fn open_fold(&mut self, view_id: ViewId, line: usize) -> bool {
        self.folds
            .get_mut(&view_id)
            .is_some_and(|folds| folds.open_at_header(self.text.slice(..), line))
    }

    pub fn open_all_folds(&mut self, view_id: ViewId) {
        self.folds.remove(&view_id);
    }

    pub fn folds_snapshot(&self, view_id: ViewId) -> FoldsSnapshot {
        FoldsSnapshot {
            folds: self.closed_folds(view_id).clone(),
            version: self.version,
        }
    }

    /// Closes the folds of a snapshot, which can be from another view of this document, and opens
    /// all others. Does nothing if the text has changed since. Set the selection afterwards.
    pub fn restore_folds(&mut self, view_id: ViewId, snapshot: &FoldsSnapshot) {
        if snapshot.version == self.version {
            self.folds.insert(view_id, snapshot.folds.clone());
        }
    }

    /// Opens the folds that the selection of a view reaches into.
    pub(super) fn reveal_selection(&mut self, view_id: ViewId) {
        if let Some(folds) = self.folds.get_mut(&view_id)
            && let Some(selection) = self.selections.get(&view_id)
        {
            folds.reveal(self.text.slice(..), selection);
        }
    }

    /// Updates the folds of all views after `changes` were applied to the text.
    pub(super) fn map_folds(&mut self, changes: &ChangeSet) {
        for folds in self.folds.values_mut() {
            folds.map(changes, self.text.slice(..));
        }
    }
}
