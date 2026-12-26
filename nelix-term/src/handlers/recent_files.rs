//! Remembers the files that are opened, and those that are left for another one.

use nelix_event::register_hook;
use nelix_view::{
    DocumentId, Editor,
    events::{DocumentDidOpen, DocumentFocusLost},
    handlers::Handlers,
};

pub(super) fn register_hooks(_handlers: &Handlers) {
    register_hook!(move |event: &mut DocumentDidOpen<'_>| {
        remember(event.editor, event.doc);
        Ok(())
    });
    register_hook!(move |event: &mut DocumentFocusLost<'_>| {
        remember(event.editor, event.doc);
        Ok(())
    });
}

fn remember(editor: &Editor, doc: DocumentId) {
    let Some(recent_files) = editor.recent_files.clone() else {
        return;
    };
    editor.remember_file(doc);
    tokio::task::spawn_blocking(move || {
        if let Err(err) = recent_files.save() {
            log::error!("Failed to save the recent files: {err}");
        }
    });
}
