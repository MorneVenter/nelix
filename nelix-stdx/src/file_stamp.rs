//! Telling cheaply whether a file may have changed.

use std::{
    fs::Metadata,
    path::Path,
    time::{Duration, SystemTime},
};

/// More than the precision of the clocks that file systems use.
const PRECISION: Duration = Duration::from_millis(100);

/// What a file's metadata says about its version. If the stamp of a file is the same as before, so
/// are its contents, unless [`FileStamp::is_recent`] was true for the earlier one. The opposite
/// doesn't hold, since the metadata can change alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    inode: (u64, u64),
    /// When the contents, the owner or the permissions last changed.
    #[cfg(unix)]
    status_changed: (i64, i64),
    #[cfg(not(unix))]
    readonly: bool,
}

impl FileStamp {
    /// The stamp of the file at `path` or the one it links to. `None` if there is no regular file.
    pub fn of(path: &Path) -> Option<Self> {
        let metadata = path.metadata().ok()?;
        metadata.is_file().then(|| Self::from(&metadata))
    }

    /// Whether the file was changed so shortly ago that another change could get the same time.
    pub fn is_recent(&self) -> bool {
        self.modified
            .is_none_or(|time| time.elapsed().is_ok_and(|age| age < PRECISION))
    }

    /// Whether the file may have changed after `time`.
    pub fn is_since(&self, time: SystemTime) -> bool {
        self.modified
            .is_none_or(|modified| modified + PRECISION >= time)
    }
}

impl From<&Metadata> for FileStamp {
    fn from(metadata: &Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            #[cfg(unix)]
            inode: (metadata.dev(), metadata.ino()),
            #[cfg(unix)]
            status_changed: (metadata.ctime(), metadata.ctime_nsec()),
            #[cfg(not(unix))]
            readonly: metadata.permissions().readonly(),
        }
    }
}

#[cfg(test)]
mod test {
    use std::fs;

    use super::*;

    #[test]
    fn changes_with_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        assert_eq!(FileStamp::of(&path), None);
        assert_eq!(FileStamp::of(dir.path()), None, "a folder has no contents");

        fs::write(&path, "one").unwrap();
        let stamp = FileStamp::of(&path).unwrap();
        assert!(stamp.is_recent());
        assert_eq!(FileStamp::of(&path), Some(stamp));

        fs::write(&path, "three").unwrap();
        assert_ne!(FileStamp::of(&path), Some(stamp));
    }

    #[test]
    fn an_old_file_is_not_recent() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let hour_ago = SystemTime::now() - Duration::from_secs(3600);
        file.as_file().set_modified(hour_ago).unwrap();
        assert!(!FileStamp::of(file.path()).unwrap().is_recent());
    }
}
