use nelix_core::{
    Tendril, Transaction,
    conflicts::{Conflict, Side, find},
};

use super::Document;

/// The merge conflicts in a document.
#[derive(Default)]
pub(super) struct Conflicts {
    found: Vec<Conflict>,
    /// Whether there were some at one time. Undoing can bring them back.
    are_expected: bool,
}

impl Document {
    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts.found
    }

    /// Searches the whole text. Conflicts appear when a file is opened or changed by git, so there
    /// is no need to do this for every edit.
    pub fn look_for_conflicts(&mut self) {
        self.conflicts.found = find(&self.text);
        self.conflicts.are_expected |= !self.conflicts.found.is_empty();
    }

    pub(super) fn update_conflicts(&mut self) {
        if self.conflicts.are_expected {
            self.conflicts.found = find(&self.text);
        }
    }

    /// Replaces the conflicts that are on one of `lines` by the version to keep. The lines are
    /// pairs of a first and a last one. `None` if there is no conflict on them.
    pub fn resolve_conflicts(&self, lines: &[(usize, usize)], side: Side) -> Option<Transaction> {
        let text = self.text.slice(..);
        let chars = |lines: std::ops::Range<usize>| {
            text.line_to_char(lines.start)..text.line_to_char(lines.end)
        };
        let is_on_line = |conflict: &&Conflict| {
            let lines = lines.iter();
            let range = &conflict.lines;
            lines
                .into_iter()
                .any(|&(first, last)| range.start <= last && first < range.end)
        };
        let mut conflicts = self.conflicts().iter().filter(is_on_line).peekable();
        conflicts.peek()?;
        let changes = conflicts.map(|conflict| {
            let kept: Tendril = conflict
                .keep(side)
                .into_iter()
                .flat_map(|lines| text.slice(chars(lines)).chunks())
                .collect();
            let range = chars(conflict.lines.clone());
            (range.start, range.end, (!kept.is_empty()).then_some(kept))
        });
        Some(Transaction::change(&self.text, changes))
    }
}
