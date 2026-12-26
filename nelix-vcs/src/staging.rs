/// The versions of a file that git has, as they would be in the working tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Versions {
    /// The one in the last commit. `None` if the file isn't in it.
    pub committed: Option<Vec<u8>>,
    /// The one that the next commit will have. `None` if it won't have the file, or if the file
    /// has conflicts.
    pub staged: Option<Vec<u8>>,
    pub has_conflict: bool,
}

/// What to do with the staged version of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexChange {
    /// Replaces it, with a text as it would be in the working tree.
    Write(Vec<u8>),
    /// The next commit deletes the file.
    Remove,
    /// Makes it the same as in the last commit.
    Reset,
}
