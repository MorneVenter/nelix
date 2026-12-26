use std::path::PathBuf;

/// What a commit says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full name.
    pub id: String,
    /// As much of the name as is needed to tell it from others.
    pub short_id: String,
    pub author: String,
    /// When the author made it, as year, month and day where they were.
    pub date: String,
    /// The first line of the message.
    pub title: String,
    /// What comes after the first line, without empty lines around it.
    pub body: String,
}

/// A file as it was in a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVersion {
    pub commit: Commit,
    /// What the file is called there. It may have been renamed since.
    pub path: PathBuf,
}

/// What a commit did to a file. The texts are as they would be in the working tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDiff {
    /// `None` if the commit added the file.
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}
