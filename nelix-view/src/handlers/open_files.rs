use std::{path::PathBuf, sync::Arc};

use crate::{DocumentId, document::DiskFile, file_watcher::FileChanges};

/// The file of a document, to follow what other programs do to it.
#[derive(Debug, Clone)]
pub struct OpenFile {
    pub doc: DocumentId,
    pub path: PathBuf,
    pub disk: Arc<DiskFile>,
    /// The workspace of the document.
    pub root: PathBuf,
    /// Whether the workspace is trusted for git.
    pub trust_full: bool,
}

#[derive(Debug)]
pub enum OpenFilesEvent {
    /// Replaces what was known about the document, such as after it got another path.
    Opened(OpenFile),
    Closed(DocumentId),
    /// The watcher reported changes.
    Changed(FileChanges),
    /// The user returned to the editor, maybe from a program that changed files.
    FocusGained,
    /// The document couldn't be saved because its file changed. With `ask`, the user chooses what
    /// to keep.
    Refused {
        doc: DocumentId,
        ask: bool,
    },
    /// The watcher didn't report a change, so it may not be watching the right folders any more.
    Missed,
    /// The places to look for changes were found.
    Found,
}
