//! Accepting a completion that its language server hasn't resolved yet.
//!
//! The item is inserted at once, so that the next key acts on the completed text. What only the
//! resolved item has, usually an edit that adds an import, is applied when the server replies. By
//! then the text may have changed, so the edits are moved to where they belong or dropped.

use std::ops::Range;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use nelix_core::{Assoc, Change, ChangeSet, Rope, Transaction};
use nelix_lsp::jsonrpc::{self, ErrorCode};
use nelix_lsp::util::generate_transaction_from_edits;
use nelix_lsp::{Client, lsp};
use nelix_view::document::{Mode, SavePoint};
use nelix_view::{Document, DocumentId, Editor, View};

use super::{edit_outside_completion, once_menu_closed};
use crate::compositor::Compositor;
use crate::job;

/// How often to ask again when a server gives up on a request because the text changed.
const RETRIES: u8 = 3;

/// A completion item that a server has been asked to resolve.
pub struct Unresolved {
    server: Arc<Client>,
    item: lsp::CompletionItem,
    /// The text that the server resolves the item for.
    text: Rope,
    reply: BoxFuture<'static, nelix_lsp::Result<lsp::CompletionItem>>,
    retries: u8,
}

impl Unresolved {
    /// Asks `server` to resolve `item`, if it can. The server must know `text` and nothing newer,
    /// so call this before inserting the item.
    pub fn request(server: &Arc<Client>, item: &lsp::CompletionItem, text: &Rope) -> Option<Self> {
        let can_resolve = matches!(
            server.capabilities().completion_provider,
            Some(lsp::CompletionOptions {
                resolve_provider: Some(true),
                ..
            })
        );
        can_resolve.then(|| Self {
            server: server.clone(),
            item: item.clone(),
            text: text.clone(),
            reply: Box::pin(server.resolve_completion_item(item)),
            retries: RETRIES,
        })
    }

    /// Applies the rest of the item when the server replies. `insertion` is the change that
    /// inserted the item, and has to be the latest change of `doc`.
    pub fn finish_later(
        self,
        doc: &mut Document,
        view: &View,
        insertion: &Transaction,
        trigger_offset: usize,
    ) {
        let insertion = insertion.changes().clone();
        let inserted = insertion
            .changes_iter()
            .find(|(from, to, _)| (*from..=*to).contains(&trigger_offset))
            .map_or(0..0, |(from, to, _)| {
                insertion.map_pos(from, Assoc::Before)..insertion.map_pos(to, Assoc::After)
            });
        let accepted = Accepted {
            doc: doc.id(),
            insertion: Some(insertion),
            inserted,
            since: doc.savepoint(view),
        };
        self.wait(accepted);
    }

    fn wait(mut self, accepted: Accepted) {
        tokio::spawn(async move {
            let reply = (&mut self.reply).await;
            job::dispatch(move |editor, compositor| {
                once_menu_closed(editor, compositor, move |editor, compositor| {
                    self.finish(reply, accepted, editor, compositor);
                });
            })
            .await;
        });
    }

    fn finish(
        self,
        reply: nelix_lsp::Result<lsp::CompletionItem>,
        accepted: Accepted,
        editor: &mut Editor,
        compositor: &mut Compositor,
    ) {
        let Some(doc) = editor.document(accepted.doc) else {
            return;
        };
        let changes = doc.changes_since(&accepted.since);
        if is_removed(&accepted.inserted, &changes) {
            log::debug!("the completion was undone or deleted before it was resolved");
            return;
        }

        let resolved = match reply {
            Ok(resolved) => resolved,
            Err(err) if self.retries > 0 && gave_up_on_old_text(&err) => {
                let inserted = changes.map_pos(accepted.inserted.start, Assoc::After)
                    ..changes.map_pos(accepted.inserted.end, Assoc::Before);
                self.ask_again(accepted.doc, inserted, editor);
                return;
            }
            Err(err) => {
                let name = self.server.name();
                log::error!("failed to resolve a completion item with {name}: {err}");
                editor.set_error(format!(
                    "{name} sent no further edits, such as imports, for the completion: {err}"
                ));
                return;
            }
        };

        // Edits and a command that came with the unresolved item have been used already.
        let edits = resolved.additional_text_edits.unwrap_or_default();
        if !edits.is_empty() && !has_edits(&self.item) {
            let encoding = self.server.offset_encoding();
            let edits = generate_transaction_from_edits(&self.text, edits, encoding);
            let edits = match &accepted.insertion {
                Some(insertion) => move_past_insertion(&edits, insertion),
                None => edits.changes_iter().collect(),
            };
            let Some(edits) = move_past_changes(edits, &changes) else {
                editor.set_error(
                    "Dropped further edits for the completion, because the text there changed",
                );
                return;
            };
            edit_outside_completion(editor, compositor, |editor| {
                apply(editor, accepted.doc, edits);
            });
        }
        if let Some(command) = resolved.command
            && self.item.command.is_none()
        {
            editor.execute_lsp_command(command, self.server.id());
        }
    }

    /// Asks for the current text, which has the completion in it.
    fn ask_again(self, doc_id: DocumentId, inserted: Range<usize>, editor: &mut Editor) {
        let view_id = editor.get_synced_view_id(doc_id);
        let view = view!(editor, view_id);
        let doc = doc_mut!(editor, &doc_id);
        let Some(request) = Self::request(&self.server, &self.item, doc.text()) else {
            return;
        };
        let request = Self {
            retries: self.retries - 1,
            ..request
        };
        request.wait(Accepted {
            doc: doc_id,
            insertion: None,
            inserted,
            since: doc.savepoint(view),
        });
    }
}

/// Where a completion was inserted, and what has to happen to edits for it.
struct Accepted {
    doc: DocumentId,
    /// The change that inserted the completion, if the server hadn't seen it when it was asked.
    insertion: Option<ChangeSet>,
    /// Where the completion is in the text of `since`.
    inserted: Range<usize>,
    /// Keeps track of the changes after the insertion.
    since: Arc<SavePoint>,
}

pub fn has_edits(item: &lsp::CompletionItem) -> bool {
    let edits = item.additional_text_edits.as_ref();
    edits.is_some_and(|edits| !edits.is_empty())
}

/// Whether the server stopped because the text changed, as inserting the completion does.
fn gave_up_on_old_text(err: &nelix_lsp::Error) -> bool {
    const SERVER_CANCELLED: i64 = -32802;
    const CONTENT_MODIFIED: i64 = -32801;
    matches!(
        err,
        nelix_lsp::Error::Rpc(jsonrpc::Error {
            code: ErrorCode::ServerError(SERVER_CANCELLED | CONTENT_MODIFIED),
            ..
        })
    )
}

/// Whether `changes` remove all of the text in `range`, as undoing its insertion does.
fn is_removed(range: &Range<usize>, changes: &ChangeSet) -> bool {
    let removed: usize = changes
        .changes_iter()
        .map(|(from, to, _)| to.min(range.end).saturating_sub(from.max(range.start)))
        .sum();
    removed >= range.len()
}

fn apply(editor: &mut Editor, doc_id: DocumentId, edits: Vec<Change>) {
    let scrolloff = editor.config().scrolloff;
    let view_id = editor.get_synced_view_id(doc_id);
    let typing = editor.mode() == Mode::Insert && view!(editor).doc == doc_id;
    let view = view_mut!(editor, view_id);
    let doc = doc_mut!(editor, &doc_id);
    let transaction = Transaction::change(doc.text(), edits.into_iter());
    doc.apply(&transaction, view.id);
    // Leaving insert mode makes one undo step of the completion, the edits and what was typed.
    if !typing {
        doc.append_changes_to_history(view);
    }
    if view.doc == doc_id {
        view.ensure_cursor_in_view(doc, scrolloff);
    }
}

/// Moves `edits`, made for the text before a completion was inserted, to the text after it.
pub fn move_past_insertion(edits: &Transaction, insertion: &ChangeSet) -> Vec<Change> {
    edits
        .changes_iter()
        .map(|(from, to, text)| {
            if from == to {
                let pos = insertion.map_pos(from, Assoc::Before);
                (pos, pos, text)
            } else {
                let from = insertion.map_pos(from, Assoc::After);
                let to = insertion.map_pos(to, Assoc::Before).max(from);
                (from, to, text)
            }
        })
        .collect()
}

/// Moves `edits` past later `changes`. Returns `None` if one of the changes was made in text that
/// an edit replaces, or removed the text around an insertion.
fn move_past_changes(edits: Vec<Change>, changes: &ChangeSet) -> Option<Vec<Change>> {
    edits
        .into_iter()
        .map(|(from, to, text)| {
            let changed = changes
                .changes_iter()
                .any(|(start, end, _)| start < to && from < end);
            if changed {
                return None;
            }
            let start = if from == to {
                Assoc::Before
            } else {
                Assoc::After
            };
            let from = changes.map_pos(from, start);
            Some((from, changes.map_pos(to, Assoc::Before), text))
        })
        .collect()
}

#[cfg(test)]
mod test {
    use super::*;

    fn change(text: &Rope, from: usize, to: usize, new: &str) -> ChangeSet {
        let new = (!new.is_empty()).then(|| new.into());
        ChangeSet::from_change(text, (from, to, new))
    }

    fn moved(edit: (usize, usize), later: (usize, usize, &str)) -> Option<(usize, usize)> {
        let text = Rope::from("héllo wörld");
        let changes = change(&text, later.0, later.1, later.2);
        let edits = move_past_changes(vec![(edit.0, edit.1, Some("x".into()))], &changes)?;
        Some((edits[0].0, edits[0].1))
    }

    #[test]
    fn text_is_removed_when_all_of_it_is_replaced() {
        let text = Rope::from("complete()");
        let removed = |from, to, new| is_removed(&(0..8), &change(&text, from, to, new));
        assert!(removed(0, 10, "com"));
        assert!(removed(0, 8, ""));
        assert!(!removed(3, 10, ""));
        assert!(!removed(3, 3, "x"));
        assert!(!is_removed(&(0..8), &ChangeSet::new(text.slice(..))));
    }

    #[test]
    fn edits_move_past_changes_elsewhere() {
        assert_eq!(moved((2, 4), (0, 0, "äb")), Some((4, 6)));
        assert_eq!(moved((2, 4), (6, 8, "")), Some((2, 4)));
        assert_eq!(moved((6, 6), (0, 3, "")), Some((3, 3)));
    }

    #[test]
    fn edits_move_past_changes_next_to_them() {
        assert_eq!(moved((2, 4), (2, 2, "ab")), Some((4, 6)));
        assert_eq!(moved((2, 4), (4, 4, "ab")), Some((2, 4)));
        assert_eq!(moved((2, 4), (0, 2, "")), Some((0, 2)));
        assert_eq!(moved((4, 4), (4, 4, "ab")), Some((4, 4)));
        assert_eq!(moved((0, 0), (0, 2, "")), Some((0, 0)));
    }

    #[test]
    fn edits_of_changed_text_are_dropped() {
        assert_eq!(moved((2, 4), (3, 3, "a")), None);
        assert_eq!(moved((2, 4), (3, 6, "")), None);
        assert_eq!(moved((2, 4), (0, 11, "new")), None);
        assert_eq!(moved((4, 4), (3, 6, "")), None);
    }
}
