//! Reloading buffers from their files.

use super::*;

/// Reload the [`Document`] from its source file.
pub(super) fn reload(
    cx: &mut compositor::Context,
    _args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    // An unfinished write would be lost, since it can read the text from the document later.
    let target = focus(cx.editor);
    cx.after_writes(move |cx| {
        // A language server can show another document meanwhile, which must not lose its changes.
        ensure!(
            focus(cx.editor) == target,
            "not reloaded, because another buffer was opened meanwhile"
        );
        reload_impl(cx)
    })
}

fn reload_impl(cx: &mut compositor::Context) -> anyhow::Result<()> {
    let scrolloff = cx.editor.config().scrolloff;
    let trust_full = doc_trust_full(cx.editor);
    let (view, doc) = current!(cx.editor);
    doc.reload(view, &cx.editor.diff_providers, trust_full)
        .map(|_| {
            view.ensure_cursor_in_view(doc, scrolloff);
        })?;
    if let Some(path) = doc.path().map(ToOwned::to_owned) {
        cx.editor
            .language_servers
            .file_event_handler
            .file_changed(path);
    }
    Ok(())
}

pub(super) fn reload_all(
    cx: &mut compositor::Context,
    _args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    // See `reload`.
    cx.after_writes(reload_all_impl)
}

fn reload_all_impl(cx: &mut compositor::Context) -> anyhow::Result<()> {
    let scrolloff = cx.editor.config().scrolloff;
    let view_id = view!(cx.editor).id;
    let mut modified = Vec::new();

    let docs_view_ids: Vec<(DocumentId, Vec<ViewId>)> = cx
        .editor
        .documents_mut()
        .filter_map(|doc| {
            if doc.is_modified() && doc.path().is_some() {
                modified.push(doc.display_name().into_owned());
                return None;
            }
            let mut view_ids: Vec<_> = doc.selections().keys().cloned().collect();

            if view_ids.is_empty() {
                doc.ensure_view_init(view_id);
                view_ids.push(view_id);
            };

            Some((doc.id(), view_ids))
        })
        .collect();

    for (doc_id, view_ids) in docs_view_ids {
        let doc = doc_mut!(cx.editor, &doc_id);

        // Every doc is guaranteed to have at least 1 view at this point.
        let view = view_mut!(cx.editor, view_ids[0]);

        // Per-document trust: each doc's workspace may differ.
        let trust_full = cx
            .editor
            .workspace_trust
            .query(
                doc.workspace_root(),
                nelix_loader::workspace_trust::TrustQuery::Git,
            )
            .is_trusted();
        if let Err(error) = doc.reload(view, &cx.editor.diff_providers, trust_full) {
            cx.editor.set_error(format!("{}", error));
            continue;
        }

        if let Some(path) = doc.path().map(ToOwned::to_owned) {
            cx.editor
                .language_servers
                .file_event_handler
                .file_changed(path);
        }

        for view_id in view_ids {
            let view = view_mut!(cx.editor, view_id);
            if view.doc.eq(&doc_id) {
                view.ensure_cursor_in_view(doc, scrolloff);
            }
        }
    }

    if !modified.is_empty() {
        modified.sort();
        bail!(
            "not reloaded because of unsaved changes: {} (use :reload to discard them)",
            modified.join(", ")
        );
    }
    Ok(())
}
