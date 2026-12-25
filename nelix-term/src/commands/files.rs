//! Runs file operations without making the editor wait for them.

use std::{collections::VecDeque, io, sync::Arc};

use nelix_lsp::Client;
use nelix_view::{Editor, file_operations::FileOperation};

use crate::{
    compositor,
    job::{Callback, Job},
};

/// Runs `operation` after letting each language server make the edits it needs, such as updating
/// imports. Finishes in the background if a server has to be asked or the operation is slow.
pub(super) fn run_operation(
    cx: &mut compositor::Context,
    operation: FileOperation,
) -> io::Result<()> {
    let servers = cx.editor.language_servers.iter_clients().cloned().collect();
    if let Some(job) = next_step(cx.editor, operation, servers)? {
        cx.jobs.add(job);
    }
    Ok(())
}

/// Asks the first interested server in `servers`, or does the operation if there are none left.
///
/// Servers are asked one after another, because each has to see the edits of the one before it.
fn next_step(
    editor: &mut Editor,
    operation: FileOperation,
    mut servers: VecDeque<Arc<Client>>,
) -> io::Result<Option<Job>> {
    while let Some(server) = servers.pop_front() {
        let Some(request) = operation.ask(&server) else {
            continue;
        };
        let basis = editor.edit_basis(None);
        return Ok(Some(followup(async move {
            let reply = request.await;
            move |editor: &mut Editor| {
                match reply {
                    Ok(edit) => {
                        let edit = edit.unwrap_or_default();
                        let encoding = server.offset_encoding();
                        if let Err(err) = editor.apply_edit_for(&basis, encoding, &edit) {
                            editor.set_error(format!(
                                "Could not make the edits from {}: {}",
                                server.name(),
                                err.kind
                            ));
                        }
                    }
                    Err(err) => log::error!("no edits from {}: {err:?}", server.name()),
                }
                next_step(editor, operation, servers).unwrap_or_else(|err| {
                    report(editor, err);
                    None
                })
            }
        })));
    }

    if operation.try_quickly()? {
        editor.file_operation_done(&operation);
        return Ok(None);
    }
    Ok(Some(followup(async move {
        let work = operation.clone();
        let result = tokio::task::spawn_blocking(move || work.perform())
            .await
            .unwrap_or_else(|err| Err(io::Error::other(err)));
        move |editor: &mut Editor| {
            match result {
                Ok(()) => editor.file_operation_done(&operation),
                Err(err) => report(editor, err),
            }
            None
        }
    })))
}

fn report(editor: &mut Editor, err: io::Error) {
    editor.set_error(format!("Could not change the file: {err}"));
}

/// Quitting waits for the job, so that a file is never left half copied.
fn followup<F>(next: impl Future<Output = F> + Send + 'static) -> Job
where
    F: FnOnce(&mut Editor) -> Option<Job> + Send + 'static,
{
    Job::with_callback(async { Ok(Callback::Followup(Box::new(next.await))) }).wait_before_exiting()
}
