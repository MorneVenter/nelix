//! Runs file operations without making the editor wait for them.

use std::{collections::VecDeque, io, sync::Arc};

use nelix_lsp::Client;
use nelix_view::{Editor, file_operations::FileOperation};

use crate::job::{Callback, Job};

/// What became of a number of operations.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub done: Vec<FileOperation>,
    pub failed: Vec<(FileOperation, io::Error)>,
}

type Finish = Box<dyn FnOnce(&mut Editor, Outcome) + Send>;

/// Operations that run one after another. One that fails doesn't stop the others.
struct Batch {
    /// The first operation, and the servers that still have to be asked about it.
    current: Option<(FileOperation, VecDeque<Arc<Client>>)>,
    waiting: VecDeque<FileOperation>,
    outcome: Outcome,
    finish: Finish,
}

/// Runs `operations` after letting each language server make the edits it needs, such as updating
/// imports, and then calls `finish`. If a server has to be asked or an operation is slow, this
/// returns a job that does the rest.
pub(crate) fn run_operations(
    editor: &mut Editor,
    operations: impl IntoIterator<Item = FileOperation>,
    finish: impl FnOnce(&mut Editor, Outcome) + Send + 'static,
) -> Option<Job> {
    let batch = Batch {
        current: None,
        waiting: operations.into_iter().collect(),
        outcome: Outcome::default(),
        finish: Box::new(finish),
    };
    batch.advance(editor)
}

impl Batch {
    /// Goes on until something takes long, and returns that as a job.
    fn advance(mut self, editor: &mut Editor) -> Option<Job> {
        loop {
            let (operation, mut servers) = match self.current.take() {
                Some(current) => current,
                None => {
                    let Some(operation) = self.waiting.pop_front() else {
                        (self.finish)(editor, self.outcome);
                        return None;
                    };
                    let servers = editor.language_servers.iter_clients().cloned().collect();
                    (operation, servers)
                }
            };

            // One after another, because each has to see the edits of the one before it.
            while let Some(server) = servers.pop_front() {
                if let Some(request) = operation.ask(&server) {
                    self.current = Some((operation, servers));
                    return Some(self.ask(editor, &server, request));
                }
            }

            match operation.try_quickly() {
                Ok(true) => self.done(editor, operation),
                Ok(false) => return Some(self.perform(operation)),
                Err(err) => self.outcome.failed.push((operation, err)),
            }
        }
    }

    fn ask(
        self,
        editor: &Editor,
        server: &Arc<Client>,
        request: impl Future<Output = nelix_lsp::Result<Option<nelix_lsp::lsp::WorkspaceEdit>>>
        + Send
        + 'static,
    ) -> Job {
        let server = server.clone();
        let basis = editor.edit_basis(None);
        followup(async move {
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
                self.advance(editor)
            }
        })
    }

    fn perform(mut self, operation: FileOperation) -> Job {
        followup(async move {
            let work = operation.clone();
            let result = tokio::task::spawn_blocking(move || work.perform())
                .await
                .unwrap_or_else(|err| Err(io::Error::other(err)));
            move |editor: &mut Editor| {
                match result {
                    Ok(()) => self.done(editor, operation),
                    Err(err) => self.outcome.failed.push((operation, err)),
                }
                self.advance(editor)
            }
        })
    }

    fn done(&mut self, editor: &mut Editor, operation: FileOperation) {
        editor.file_operation_done(&operation);
        self.outcome.done.push(operation);
    }
}

/// Quitting waits for the job, so that a file is never left half copied.
fn followup<F>(next: impl Future<Output = F> + Send + 'static) -> Job
where
    F: FnOnce(&mut Editor) -> Option<Job> + Send + 'static,
{
    Job::with_callback(async { Ok(Callback::Followup(Box::new(next.await))) }).wait_before_exiting()
}
