use std::path::PathBuf;

/// How a file differs. A file that is staged only in part has two of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: PathBuf,
    pub kind: ChangeKind,
    /// Whether this is between the last commit and what is staged. Otherwise it is between what
    /// is staged and the file on disk.
    pub is_staged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    /// If this isn't staged, git doesn't track the file yet.
    New,
    Modified,
    /// The change conflicts with a different one.
    Conflict,
    Deleted,
    Renamed {
        from: PathBuf,
    },
}
