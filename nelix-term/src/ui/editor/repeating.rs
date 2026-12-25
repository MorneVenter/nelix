//! Repeating the last insert.

use std::{mem::take, sync::Arc};

use nelix_core::{Change, Transaction};
use nelix_view::{document::SavePoint, input::KeyEvent};

use super::EditorView;
use crate::commands;

#[derive(Debug, Clone)]
pub enum InsertEvent {
    Key(KeyEvent),
    CompletionApply {
        trigger_offset: usize,
        changes: Vec<Change>,
    },
    TriggerCompletion,
    RequestCompletion,
}

/// Repeating the last insert, which can be interrupted by programs that it runs.
#[derive(Default)]
pub(super) struct InsertRepeat {
    /// How often to start over once `events` is empty.
    pub(super) count: usize,
    pub(super) events: std::vec::IntoIter<InsertEvent>,
    pub(super) last_savepoint: Option<Arc<SavePoint>>,
    pub(super) last_request_savepoint: Option<Arc<SavePoint>>,
}

impl EditorView {
    /// Repeats the last insert, continuing from where `repeat` left off.
    pub(super) fn repeat_insert(&mut self, cxt: &mut commands::Context, mut repeat: InsertRepeat) {
        loop {
            if cxt.editor.should_close() {
                return;
            }
            match repeat.events.next() {
                Some(event) => self.repeat_insert_event(cxt, event, &mut repeat),
                None if repeat.count == 0 => return,
                None => {
                    // first execute whatever put us into insert mode
                    self.last_insert.0.execute(cxt);
                    // then replay the inputs
                    repeat = InsertRepeat {
                        count: repeat.count - 1,
                        events: self.last_insert.1.clone().into_iter(),
                        last_savepoint: None,
                        last_request_savepoint: None,
                    };
                }
            }
            if cxt.jobs.foreground.is_running() {
                Self::defer(cxt, move |view, cxt| view.repeat_insert(cxt, repeat));
                return;
            }
        }
    }

    fn repeat_insert_event(
        &mut self,
        cxt: &mut commands::Context,
        event: InsertEvent,
        repeat: &mut InsertRepeat,
    ) {
        match event {
            InsertEvent::Key(key) => self.insert_mode(cxt, key),
            InsertEvent::CompletionApply {
                trigger_offset,
                changes,
            } => {
                let (view, doc) = current!(cxt.editor);

                if let Some(last_savepoint) = repeat.last_savepoint.as_deref() {
                    doc.restore(view, last_savepoint, true);
                }

                let text = doc.text().slice(..);
                let cursor = doc.selection(view.id).primary().cursor(text);

                let tx = Transaction::change(
                    doc.text(),
                    shift_changes(changes, trigger_offset, cursor, text.len_chars()).into_iter(),
                );
                doc.apply(&tx, view.id);
            }
            InsertEvent::TriggerCompletion => {
                repeat.last_savepoint = take(&mut repeat.last_request_savepoint);
            }
            InsertEvent::RequestCompletion => {
                let (view, doc) = current!(cxt.editor);
                repeat.last_request_savepoint = Some(doc.savepoint(view));
            }
        }
    }
}

/// Moves the changes of a completion accepted at `trigger_offset` to `cursor` to repeat it there.
///
/// The repeated completion can replace more text than there is around the cursor.
fn shift_changes(
    changes: Vec<Change>,
    trigger_offset: usize,
    cursor: usize,
    len: usize,
) -> Vec<Change> {
    let shift = |pos: usize| (pos + cursor).saturating_sub(trigger_offset).min(len);
    changes
        .into_iter()
        .map(|(start, end, text)| (shift(start), shift(end), text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_completion_stays_in_the_document() {
        let changes = vec![(4, 9, Some("word".into()))];
        assert_eq!(
            shift_changes(changes.clone(), 6, 7, 20),
            [(5, 10, Some("word".into()))]
        );
        // Fewer characters follow the cursor than followed the original completion.
        assert_eq!(
            shift_changes(changes.clone(), 6, 7, 8),
            [(5, 8, Some("word".into()))]
        );
        // Fewer characters precede it.
        assert_eq!(
            shift_changes(changes, 6, 1, 20),
            [(0, 4, Some("word".into()))]
        );
    }
}
