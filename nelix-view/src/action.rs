use std::{borrow::Cow, fmt};

use futures_util::future::BoxFuture;
use nelix_lsp::{LanguageServerId, OffsetEncoding, lsp};

use crate::{DocumentId, Editor, handlers::lsp::EditBasis};

/// The rest of an action that has to wait, for example for a language server. Run what it resolves
/// to on the main thread.
pub type PendingAction = BoxFuture<'static, Box<dyn FnOnce(&mut Editor) + Send>>;

type RunAction = dyn Fn(&mut Editor) -> Option<PendingAction> + Send + Sync;

/// A titled action against the editor, shown in the code action menu.
///
/// LSP code actions are converted into `Action`s, but the type is provider-agnostic: internal
/// features (for example the spell checker) produce `Action`s the same way, so they appear in the
/// same menu without the menu knowing where they came from.
pub struct Action {
    title: Cow<'static, str>,
    /// Sort key; higher priority actions are shown first. See `lsp_code_action_priority`.
    pub priority: u8,
    action: Box<RunAction>,
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Action")
            .field("title", &self.title)
            .field("priority", &self.priority)
            .finish_non_exhaustive()
    }
}

impl Action {
    pub fn new<T, F>(title: T, priority: u8, action: F) -> Self
    where
        T: Into<Cow<'static, str>>,
        F: Fn(&mut Editor) -> Option<PendingAction> + Send + Sync + 'static,
    {
        Self {
            title: title.into(),
            priority,
            action: Box::new(action),
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Runs the action. Whatever can't be done without waiting is returned.
    #[must_use]
    pub fn execute(&self, editor: &mut Editor) -> Option<PendingAction> {
        (self.action)(editor)
    }

    /// Builds an `Action` from an LSP code action or command.
    pub fn lsp(
        server_id: LanguageServerId,
        action: lsp::CodeActionOrCommand,
        doc_id: DocumentId,
        version: i32,
    ) -> Self {
        let title = match &action {
            lsp::CodeActionOrCommand::CodeAction(action) => action.title.clone(),
            lsp::CodeActionOrCommand::Command(command) => command.title.clone(),
        };
        let priority = lsp_code_action_priority(&action);

        Self::new(title, priority, move |editor| {
            if editor.document(doc_id).map(|doc| doc.version()) != Some(version) {
                editor.set_error("Document changed since code actions were requested");
                return None;
            }
            let Some(language_server) = editor.language_server_by_id(server_id) else {
                editor.set_error("Language Server disappeared");
                return None;
            };
            let offset_encoding = language_server.offset_encoding();
            let code_action = match &action {
                lsp::CodeActionOrCommand::Command(command) => {
                    log::debug!("code action command: {:?}", command);
                    editor.execute_lsp_command(command.clone(), server_id);
                    return None;
                }
                lsp::CodeActionOrCommand::CodeAction(code_action) => code_action,
            };
            log::debug!("code action: {:?}", code_action);

            // We support lsp "codeAction/resolve" for `edit` and `command` fields.
            let request = if code_action.edit.is_none() || code_action.command.is_none() {
                language_server.resolve_code_action(code_action)
            } else {
                None
            };
            let basis = editor.edit_basis(doc_id);
            let code_action = code_action.clone();
            let Some(request) = request else {
                run_code_action(editor, server_id, offset_encoding, &code_action, &basis);
                return None;
            };
            Some(Box::pin(async move {
                let reply = request.await;
                let finish: Box<dyn FnOnce(&mut Editor) + Send> = Box::new(move |editor| {
                    let code_action = match reply {
                        Ok(resolved) => resolved,
                        // Servers may fail to resolve an action that was complete already.
                        Err(err) if code_action.edit.is_some() || code_action.command.is_some() => {
                            log::error!("failed to resolve a code action: {err}");
                            code_action
                        }
                        Err(err) => {
                            editor.set_error(format!("Could not run the code action: {err}"));
                            return;
                        }
                    };
                    run_code_action(editor, server_id, offset_encoding, &code_action, &basis);
                });
                finish
            }))
        })
    }
}

/// Applies the edit of a code action, then runs its command, unless the document has changed.
fn run_code_action(
    editor: &mut Editor,
    server_id: LanguageServerId,
    offset_encoding: OffsetEncoding,
    code_action: &lsp::CodeAction,
    basis: &EditBasis,
) {
    let no_edit = lsp::WorkspaceEdit::default();
    let edit = code_action.edit.as_ref().unwrap_or(&no_edit);
    if let Err(err) = editor.apply_edit_for(basis, offset_encoding, edit) {
        editor.set_error(format!("Could not run the code action: {}", err.kind));
        return;
    }
    if let Some(command) = &code_action.command {
        editor.execute_lsp_command(command.clone(), server_id);
    }
}

/// Computes the sort priority for an LSP code action; higher is shown first.
///
/// This roughly matches VSCode's ordering: code actions are sorted first by the category declared
/// on the `kind` field, then by whether they fix a diagnostic, then by whether they are marked
/// preferred. See <https://github.com/microsoft/vscode/blob/eaec601dd69aeb4abb63b9601a6f44308c8d8c6e/src/vs/editor/contrib/codeAction/browser/codeActionWidget.ts>.
fn lsp_code_action_priority(action: &lsp::CodeActionOrCommand) -> u8 {
    // The `kind` field is open ended in the LSP spec, but in practice a closed set of common values
    // (mostly suggested by the spec) is used. VSCode shows these as menu headers; we don't, but we
    // sort by them the same way.
    let category = if let lsp::CodeActionOrCommand::CodeAction(lsp::CodeAction {
        kind: Some(kind),
        ..
    }) = action
    {
        let mut components = kind.as_str().split('.');
        match components.next() {
            Some("quickfix") => 7,
            Some("refactor") => match components.next() {
                Some("extract") => 6,
                Some("inline") => 5,
                Some("rewrite") => 4,
                Some("move") => 3,
                Some("surround") => 2,
                _ => 1,
            },
            Some("source") => 1,
            _ => 0,
        }
    } else {
        0
    };
    let fixes_diagnostic = matches!(
        action,
        lsp::CodeActionOrCommand::CodeAction(lsp::CodeAction {
            diagnostics: Some(diagnostics),
            ..
        }) if !diagnostics.is_empty()
    );
    let is_preferred = matches!(
        action,
        lsp::CodeActionOrCommand::CodeAction(lsp::CodeAction {
            is_preferred: Some(true),
            ..
        })
    );

    // Weight the criteria so their scores can't overlap: two actions in the same category sort
    // closer than actions in different categories, with `fixes_diagnostic` and `is_preferred`
    // breaking ties.
    let mut priority = category * 4;
    if fixes_diagnostic {
        priority += 2;
    }
    if is_preferred {
        priority += 1;
    }
    priority
}
