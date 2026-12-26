//! The colors of a side-by-side diff.

use std::ops;

use nelix_core::{
    side_by_side::Change,
    syntax::{Highlight, OverlayHighlights},
};
use nelix_vcs::changed_words;
use nelix_view::{
    Document, Theme, View,
    comparison::{ComparedSide, Comparison},
};

use super::EditorView;

pub(super) struct ChangeColors {
    pub lines: Vec<(Highlight, ops::Range<usize>)>,
    pub overlays: [OverlayHighlights; 2],
}

impl EditorView {
    /// The colors of the visible lines and words that differ from the other side.
    pub(super) fn change_colors(
        comparison: &Comparison,
        doc: &Document,
        other: &Document,
        view: &View,
        theme: &Theme,
    ) -> Option<ChangeColors> {
        let side = comparison.side(view.id)?;
        let (line_scope, word_scope) = match side.is_old {
            true => ("diff.minus.line", "diff.minus.text"),
            false => ("diff.plus.line", "diff.plus.text"),
        };
        let line_highlight = theme.find_highlight_exact(line_scope)?;
        let word_highlight = theme.find_highlight_exact(word_scope)?;

        let (text, other_text) = (doc.text().slice(..), other.text().slice(..));
        let visible = view.first_doc_line(doc)..view.estimate_last_doc_line(doc) + 1;
        let mut lines = Vec::new();
        let mut words = Vec::new();
        let own = |change: &Change| ComparedSide::lines(change, side.is_old);
        let first = side
            .changes
            .partition_point(|change| own(change)[0].end <= visible.start);
        for change in &side.changes[first..] {
            let [changed, others] = own(change);
            if changed.start >= visible.end {
                break;
            }
            // The changes can be about slightly older text.
            if changed.end > text.len_lines() || others.end > other_text.len_lines() {
                break;
            }
            if changed.is_empty() {
                continue;
            }
            let start = text.line_to_char(changed.start);
            let part = text.slice(start..text.line_to_char(changed.end));
            let other_part = other_text
                .slice(other_text.line_to_char(others.start)..other_text.line_to_char(others.end));
            let [part, _] = changed_words(part, other_part);
            let part = part
                .into_iter()
                .map(|range| (word_highlight, start + range.start..start + range.end));
            words.extend(part);
            lines.push((line_highlight, changed));
        }
        let line_text = lines
            .iter()
            .map(|(highlight, lines)| {
                let chars = text.line_to_char(lines.start)..text.line_to_char(lines.end);
                (*highlight, chars)
            })
            .collect();
        let overlays = [line_text, words];
        Some(ChangeColors {
            lines,
            overlays: overlays.map(|highlights| OverlayHighlights::Heterogenous { highlights }),
        })
    }
}
