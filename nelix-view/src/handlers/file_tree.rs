use std::{collections::HashSet, path::PathBuf};

use crate::file_watcher::FileChanges;

/// What the background work for the file tree depends on.
#[derive(Debug)]
pub enum FileTreeEvent {
    /// The tree is shown, or its open folders are different ones now.
    Shown {
        root: PathBuf,
        /// The folders to read and watch.
        folders: HashSet<PathBuf>,
        /// Whether the workspace is trusted for git.
        trust_full: bool,
    },
    Closed,
    /// Everything in the workspace is needed for a filter.
    Filtered {
        root: PathBuf,
        include_hidden: bool,
    },
    /// Something may have changed: the editor did it itself, or the user returned from another
    /// program.
    Refresh,
    /// The watcher reported changes.
    Changed(FileChanges),
}
