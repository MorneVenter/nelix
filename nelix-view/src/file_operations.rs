//! Creating, copying, moving and deleting files, and keeping open documents and language servers
//! in step with it.
//!
//! An operation has three parts, so that callers never have to block the event loop:
//! 1. [`FileOperation::ask`] asks each language server which edits should come first.
//! 2. [`FileOperation::try_quickly`] or [`FileOperation::perform`] changes the file system.
//! 3. [`Editor::file_operation_done`] updates the editor.

use std::{
    fs,
    future::Future,
    io,
    path::{Path, PathBuf},
};

use nelix_lsp::{Client, lsp::WorkspaceEdit};
use nelix_stdx::path::canonicalize;

use crate::{DocumentId, Editor};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOperation {
    Create {
        path: PathBuf,
        is_dir: bool,
    },
    Copy {
        from: PathBuf,
        to: PathBuf,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
    },
    Delete {
        path: PathBuf,
        is_dir: bool,
        recursive: bool,
    },
}

impl FileOperation {
    pub fn create(path: &Path, is_dir: bool) -> Self {
        let path = canonicalize(path);
        Self::Create { path, is_dir }
    }

    pub fn copy(from: &Path, to: &Path) -> Self {
        let (from, to) = (canonicalize(from), canonicalize(to));
        Self::Copy { from, to }
    }

    pub fn r#move(from: &Path, to: &Path) -> Self {
        let (from, to) = (canonicalize(from), canonicalize(to));
        Self::Move { from, to }
    }

    pub fn delete(path: &Path, recursive: bool) -> Self {
        let path = canonicalize(path);
        Self::Delete {
            is_dir: path.is_dir(),
            path,
            recursive,
        }
    }

    /// Asks a language server which edits to make before the operation, such as updating imports.
    /// `None` means that it isn't interested. Only call this before the operation.
    pub fn ask(
        &self,
        server: &Client,
    ) -> Option<impl Future<Output = nelix_lsp::Result<Option<WorkspaceEdit>>> + Send + use<>> {
        use futures_util::FutureExt;
        if !server.is_initialized() {
            return None;
        }
        match self {
            Self::Create { path, is_dir } => server.will_create(path, *is_dir).map(|it| it.boxed()),
            Self::Copy { from, to } => server.will_create(to, from.is_dir()).map(|it| it.boxed()),
            Self::Move { from, to } => server
                .will_rename(from, to, from.is_dir())
                .map(|it| it.boxed()),
            Self::Delete { path, is_dir, .. } => {
                server.will_delete(path, *is_dir).map(|it| it.boxed())
            }
        }
    }

    /// Does the operation if that can't take long. Returns false if it still has to be done with
    /// [`Self::perform`], on a thread where that may block.
    pub fn try_quickly(&self) -> io::Result<bool> {
        match self {
            Self::Create { path, is_dir } => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                if *is_dir {
                    fs::create_dir(path)?;
                } else {
                    fs::write(path, [])?;
                }
                Ok(true)
            }
            Self::Copy { .. } => Ok(false),
            Self::Move { from, to } => {
                if from == to || !from.exists() {
                    // A document that was never saved only gets a new path.
                    return Ok(true);
                }
                match fs::rename(from, to) {
                    Err(err) if err.kind() == io::ErrorKind::CrossesDevices => Ok(false),
                    result => result.map(|()| true),
                }
            }
            Self::Delete {
                path, recursive, ..
            } => {
                if !fs::symlink_metadata(path)?.is_dir() {
                    fs::remove_file(path)?;
                } else if !recursive {
                    fs::remove_dir(path)?;
                } else {
                    return Ok(false);
                }
                Ok(true)
            }
        }
    }

    /// Does the operation, however long it takes.
    pub fn perform(&self) -> io::Result<()> {
        if self.try_quickly()? {
            return Ok(());
        }
        match self {
            Self::Create { .. } => Ok(()),
            Self::Copy { from, to } => copy(from, to),
            Self::Move { from, to } => {
                copy(from, to)?;
                remove(from)
            }
            Self::Delete { path, .. } => remove(path),
        }
    }
}

fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Copies a file or folder. `to` only appears once the copy is complete, so a failure leaves
/// nothing half finished in its place.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if to.starts_with(from) {
        let message = "a folder can't be put inside itself";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    let parent = to
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the target is not a path"))?;
    // Beside the target, so that the final rename stays on one file system.
    let staging = tempfile::Builder::new()
        .prefix(".nlx-copy-")
        .tempdir_in(parent)?;
    let staged = staging.path().join("copy");
    copy_entry(from, &staged)?;
    fs::rename(&staged, to)
}

fn copy_entry(from: &Path, to: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(from)?;
    if metadata.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_entry(&entry.path(), &to.join(entry.file_name()))?;
        }
        return fs::set_permissions(to, metadata.permissions());
    }
    if metadata.is_symlink() {
        return copy_symlink(from, to);
    }
    if !metadata.is_file() {
        let message = format!("{} is not a regular file", from.display());
        return Err(io::Error::new(io::ErrorKind::Unsupported, message));
    }
    // Copies the permissions too.
    fs::copy(from, to)?;
    let keep_metadata = || {
        // With a new time, the editor would think that another program had changed the file.
        fs::OpenOptions::new()
            .read(true)
            .write(cfg!(windows))
            .open(to)?
            .set_modified(metadata.modified()?)?;
        nelix_stdx::faccess::copy_metadata(from, to)
    };
    if let Err(err) = keep_metadata() {
        log::warn!("failed to copy the metadata of {}: {err}", from.display());
    }
    Ok(())
}

#[cfg(unix)]
fn copy_symlink(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

#[cfg(windows)]
fn copy_symlink(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let target = fs::read_link(from)?;
    if from.is_dir() {
        symlink_dir(target, to)
    } else {
        symlink_file(target, to)
    }
}

impl Editor {
    /// Does an operation that a language server asked for, waiting for the file system. Servers
    /// aren't asked for more edits first: the one that wants this may itself be waiting for us.
    pub(crate) fn run_file_operation(&mut self, operation: &FileOperation) -> io::Result<()> {
        operation.perform()?;
        self.file_operation_done(operation);
        Ok(())
    }

    /// Updates open documents and tells language servers about an operation that succeeded.
    pub fn file_operation_done(&mut self, operation: &FileOperation) {
        if let FileOperation::Move { from, to } = operation {
            if from == to {
                return;
            }
            for (id, path) in self.documents_moved_with(from, to) {
                self.set_doc_path(id, &path);
            }
        }

        for server in self.language_servers.iter_clients() {
            // Moving a document may have started a server, which can't take notifications yet.
            if !server.is_initialized() {
                continue;
            }
            match operation {
                FileOperation::Create { path, is_dir } => server.did_create(path, *is_dir),
                FileOperation::Copy { to, .. } => server.did_create(to, to.is_dir()),
                FileOperation::Move { from, to } => server.did_rename(from, to, to.is_dir()),
                FileOperation::Delete { path, is_dir, .. } => server.did_delete(path, *is_dir),
            };
        }

        let changed = match operation {
            FileOperation::Create { path, .. } | FileOperation::Delete { path, .. } => vec![path],
            FileOperation::Copy { to, .. } => vec![to],
            FileOperation::Move { from, to } => vec![from, to],
        };
        for path in changed {
            let handler = &self.language_servers.file_event_handler;
            handler.file_changed(path.clone());
        }
    }

    /// The document at `from`, or if that is a folder those inside it, with their new paths.
    fn documents_moved_with(&self, from: &Path, to: &Path) -> Vec<(DocumentId, PathBuf)> {
        self.documents()
            .filter_map(|doc| {
                let rest = doc.path()?.strip_prefix(from).ok()?;
                let path = if rest.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(rest)
                };
                Some((doc.id(), path))
            })
            .collect()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn copying_a_folder_keeps_its_contents() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from");
        fs::create_dir_all(from.join("inner")).unwrap();
        fs::write(from.join("inner/file"), "text").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("inner/file", from.join("link")).unwrap();

        let to = dir.path().join("to");
        FileOperation::copy(&from, &to).perform().unwrap();
        assert_eq!(fs::read_to_string(to.join("inner/file")).unwrap(), "text");
        #[cfg(unix)]
        assert_eq!(
            fs::read_link(to.join("link")).unwrap(),
            Path::new("inner/file")
        );
        assert!(from.exists());
        let modified = |path: PathBuf| fs::metadata(path).unwrap().modified().unwrap();
        assert_eq!(
            modified(to.join("inner/file")),
            modified(from.join("inner/file"))
        );
        // The staging folder is gone.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_failed_copy_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        let copy = FileOperation::copy(&missing, &dir.path().join("to"));
        assert!(copy.perform().is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_is_not_copied_into_itself() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("inside");
        assert!(FileOperation::copy(dir.path(), &inside).perform().is_err());
    }

    #[test]
    fn deleting_a_full_folder_has_to_be_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("file"), "").unwrap();
        assert!(FileOperation::delete(&folder, false).perform().is_err());
        assert!(folder.join("file").exists());
        FileOperation::delete(&folder, true).perform().unwrap();
        assert!(!folder.exists());
    }

    /// `/dev/shm` is a file system of its own.
    #[cfg(target_os = "linux")]
    #[test]
    fn moving_to_another_file_system() {
        use std::os::unix::fs::MetadataExt;
        let from_dir = tempfile::tempdir().unwrap();
        let Ok(to_dir) = tempfile::tempdir_in("/dev/shm") else {
            return;
        };
        let device = |path: &Path| fs::metadata(path).unwrap().dev();
        if device(from_dir.path()) == device(to_dir.path()) {
            return;
        }
        let (from, to) = (from_dir.path().join("a"), to_dir.path().join("b"));
        fs::write(&from, "text").unwrap();
        let operation = FileOperation::r#move(&from, &to);
        assert!(!operation.try_quickly().unwrap());
        operation.perform().unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "text");
        assert!(!from.exists());
    }
}
