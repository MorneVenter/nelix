//! Creating, copying, moving, trashing and deleting files, and keeping open documents and language
//! servers in step with it.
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
use same_file::is_same_file;

use crate::{DocumentId, Editor};

/// What to do if there is something at the target already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    /// Fail and leave it alone.
    Keep,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOperation {
    Create {
        path: PathBuf,
        is_dir: bool,
        existing: Existing,
    },
    Copy {
        from: PathBuf,
        to: PathBuf,
        existing: Existing,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
        existing: Existing,
    },
    /// Moves something to the trash of the system.
    Trash { path: PathBuf, is_dir: bool },
    Delete {
        path: PathBuf,
        is_dir: bool,
        recursive: bool,
    },
}

impl FileOperation {
    pub fn create(path: &Path, is_dir: bool, existing: Existing) -> Self {
        let path = canonicalize(path);
        Self::Create {
            path,
            is_dir,
            existing,
        }
    }

    pub fn copy(from: &Path, to: &Path, existing: Existing) -> Self {
        let (from, to) = (canonicalize(from), canonicalize(to));
        Self::Copy { from, to, existing }
    }

    pub fn r#move(from: &Path, to: &Path, existing: Existing) -> Self {
        let from = canonicalize(from);
        let to = move_target(&from, to);
        Self::Move { from, to, existing }
    }

    pub fn trash(path: &Path) -> Self {
        let path = canonicalize(path);
        Self::Trash {
            is_dir: path.is_dir(),
            path,
        }
    }

    pub fn delete(path: &Path, recursive: bool) -> Self {
        let path = canonicalize(path);
        Self::Delete {
            is_dir: path.is_dir(),
            path,
            recursive,
        }
    }

    /// What the operation is about: the file or folder that it creates or takes something from.
    pub fn subject(&self) -> &Path {
        match self {
            Self::Create { path, .. } | Self::Trash { path, .. } | Self::Delete { path, .. } => {
                path
            }
            Self::Copy { from, .. } | Self::Move { from, .. } => from,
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
            Self::Create { path, is_dir, .. } => {
                server.will_create(path, *is_dir).map(|it| it.boxed())
            }
            Self::Copy { from, to, .. } => {
                server.will_create(to, from.is_dir()).map(|it| it.boxed())
            }
            Self::Move { from, to, .. } => server
                .will_rename(from, to, from.is_dir())
                .map(|it| it.boxed()),
            Self::Trash { path, is_dir } | Self::Delete { path, is_dir, .. } => {
                server.will_delete(path, *is_dir).map(|it| it.boxed())
            }
        }
    }

    /// Does the operation if that can't take long. Returns false if it still has to be done with
    /// [`Self::perform`], on a thread where that may block.
    pub fn try_quickly(&self) -> io::Result<bool> {
        match self {
            Self::Create {
                path,
                is_dir,
                existing,
            } => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                if *is_dir {
                    fs::create_dir(path)?;
                } else if *existing == Existing::Replace {
                    fs::write(path, [])?;
                } else {
                    fs::File::create_new(path)?;
                }
                Ok(true)
            }
            Self::Copy { .. } | Self::Trash { .. } => Ok(false),
            Self::Move { from, to, existing } => {
                if from == to || !exists(from) {
                    // A document that was never saved only gets a new path.
                    return Ok(true);
                }
                prepare_target(from, to, *existing)?;
                if must_set_aside(from, to) {
                    // Deleting a replaced folder can take long.
                    return Ok(false);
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
                    remove(path)?;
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
            Self::Copy { from, to, existing } => {
                prepare_target(from, to, *existing)?;
                copy(from, to)
            }
            Self::Move { from, to, .. } => match put_in_place(from, to) {
                Err(err) if err.kind() == io::ErrorKind::CrossesDevices => {
                    copy(from, to)?;
                    remove(from)
                }
                result => result,
            },
            Self::Trash { path, .. } => move_to_trash(path),
            Self::Delete { path, .. } => remove(path),
        }
    }
}

/// Whether [`FileOperation::Trash`] can be expected to work. A trash on a machine that is only
/// reached over SSH is one that nobody looks into or empties.
pub fn has_trash() -> bool {
    !["SSH_CONNECTION", "SSH_TTY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

fn move_to_trash(path: &Path) -> io::Result<()> {
    #[allow(unused_mut, reason = "only macOS has something to set")]
    let mut trash = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // Asking Finder needs a permission, and doesn't work without a desktop.
        trash.set_delete_method(DeleteMethod::NsFileManager);
    }
    trash.delete(path).map_err(|err| match err {
        trash::Error::Os { description, .. } | trash::Error::Unknown { description } => {
            io::Error::other(description)
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        trash::Error::FileSystem { source, .. } => source,
        trash::Error::CouldNotAccess { .. } => io::Error::from(io::ErrorKind::NotFound),
        err => io::Error::other(err),
    })
}

fn remove(path: &Path) -> io::Result<()> {
    let file_type = fs::symlink_metadata(path)?.file_type();
    if file_type.is_dir() {
        return fs::remove_dir_all(path);
    }
    // A link to a folder is a kind of folder there.
    #[cfg(windows)]
    if std::os::windows::fs::FileTypeExt::is_symlink_dir(&file_type) {
        return fs::remove_dir(path);
    }
    fs::remove_file(path)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// The full path of `to`, for moving `from` there.
///
/// On Windows, [`canonicalize`] takes the case of a name from the disk. That would undo a change of
/// only the case.
pub fn move_target(from: &Path, to: &Path) -> PathBuf {
    let target = canonicalize(to);
    match to.file_name() {
        Some(name) if target == from => target.with_file_name(name),
        _ => target,
    }
}

/// Whether something other than `from` is at `to`.
///
/// Where case doesn't matter, changing only the case of a name leads to the same file. Links also
/// do, but replacing the file that a link leads to with the link would lose the file.
pub fn is_taken(from: &Path, to: &Path) -> bool {
    if !exists(to) {
        return false;
    }
    let has_entry = || {
        let mut entries = fs::read_dir(to.parent()?).ok()?;
        Some(
            entries.any(|it| it.is_ok_and(|it| Some(it.file_name().as_os_str()) == to.file_name())),
        )
    };
    from != to && (!is_same_file(from, to).unwrap_or(false) || has_entry().unwrap_or(true))
}

/// Checks that `from` can be put at `to`, and creates the folder that `to` is in.
fn prepare_target(from: &Path, to: &Path, existing: Existing) -> io::Result<()> {
    if to != from && to.starts_with(from) {
        return Err(invalid("a folder can't be put inside itself"));
    }
    if to != from && from.starts_with(to) {
        return Err(invalid("it can't replace the folder that it is in"));
    }
    if existing == Existing::Keep && is_taken(from, to) {
        let message = format!("{} already exists", to.display());
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, message));
    }
    match to.parent() {
        Some(parent) => fs::create_dir_all(parent),
        None => Err(invalid("the target is not a path")),
    }
}

/// Whether something is at `to` that renaming `from` can't replace.
fn must_set_aside(from: &Path, to: &Path) -> bool {
    let is_folder = |path: &Path| path.symlink_metadata().is_ok_and(|it| it.is_dir());
    (is_folder(from) || is_folder(to)) && is_taken(from, to)
}

/// Renames `from` to `to`, replacing what is there. If that fails, nothing changes.
fn put_in_place(from: &Path, to: &Path) -> io::Result<()> {
    if !must_set_aside(from, to) {
        return fs::rename(from, to);
    }
    let parent = to
        .parent()
        .ok_or_else(|| invalid("the target is not a path"))?;
    let aside = tempfile::Builder::new()
        .prefix(".nlx-replaced-")
        .tempdir_in(parent)?;
    let old = aside.path().join("old");
    fs::rename(to, &old)?;
    let Err(err) = fs::rename(from, to) else {
        // The new one is in place, so what remains is only clutter.
        if let Err(err) = aside.close() {
            log::error!("could not delete what was replaced: {err}");
        }
        return Ok(());
    };
    if let Err(restoring) = fs::rename(&old, to) {
        // Without this it would be deleted.
        let kept = aside.keep();
        log::error!("could not restore {}: {restoring}", to.display());
        let message = format!("{err}. What was there is now in {}", kept.display());
        return Err(io::Error::other(message));
    }
    Err(err)
}

/// Copies a file or folder. `to` only appears once the copy is complete, so a failure leaves
/// nothing half finished in its place.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let parent = to
        .parent()
        .ok_or_else(|| invalid("the target is not a path"))?;
    // Beside the target, so that the final rename stays on one file system.
    let staging = tempfile::Builder::new()
        .prefix(".nlx-copy-")
        .tempdir_in(parent)?;
    let staged = staging.path().join("copy");
    copy_entry(from, &staged)?;
    put_in_place(&staged, to)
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
        match operation {
            FileOperation::Move { from, to, .. } => {
                if from == to {
                    return;
                }
                let moved = self.documents_moved_with(from, to);
                for (id, path) in &moved {
                    if let Some(replaced) = self.document_id_by_path(path)
                        && replaced != *id
                    {
                        self.document_was_replaced(replaced);
                    }
                    self.set_doc_path(*id, path);
                }
            }
            FileOperation::Trash { path, .. } | FileOperation::Delete { path, .. } => {
                for doc in self.documents_mut() {
                    if doc.path().is_some_and(|it| it.starts_with(path)) {
                        doc.file_was_deleted();
                    }
                }
            }
            FileOperation::Create { .. } | FileOperation::Copy { .. } => (),
        }

        for server in self.language_servers.iter_clients() {
            // Moving a document may have started a server, which can't take notifications yet.
            if !server.is_initialized() {
                continue;
            }
            match operation {
                FileOperation::Create { path, is_dir, .. } => server.did_create(path, *is_dir),
                FileOperation::Copy { to, .. } => server.did_create(to, to.is_dir()),
                FileOperation::Move { from, to, .. } => server.did_rename(from, to, to.is_dir()),
                FileOperation::Trash { path, is_dir }
                | FileOperation::Delete { path, is_dir, .. } => server.did_delete(path, *is_dir),
            };
        }

        let changed = match operation {
            FileOperation::Create { path, .. }
            | FileOperation::Trash { path, .. }
            | FileOperation::Delete { path, .. } => vec![path],
            FileOperation::Copy { to, .. } => vec![to],
            FileOperation::Move { from, to, .. } => vec![from, to],
        };
        for path in changed {
            let handler = &self.language_servers.file_event_handler;
            handler.file_changed(path.clone());
        }
    }

    /// Another document takes over the path of this one, whose file was replaced.
    fn document_was_replaced(&mut self, id: DocumentId) {
        // Fails if there are unsaved changes, which are kept in a buffer without a file.
        if self.close_document(id, false).is_err()
            && let Some(doc) = self.document_mut(id)
        {
            for server in doc.language_servers() {
                server.text_document_did_close(doc.identifier());
            }
            doc.language_servers.clear();
            doc.set_path(None);
            let _ = self
                .handlers
                .open_files
                .send(crate::handlers::open_files::OpenFilesEvent::Closed(id));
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
        FileOperation::copy(&from, &to, Existing::Keep)
            .perform()
            .unwrap();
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
        let copy = FileOperation::copy(&missing, &dir.path().join("to"), Existing::Keep);
        assert!(copy.perform().is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_replace_the_file_it_leads_to() {
        let dir = tempfile::tempdir().unwrap();
        let (file, link) = (dir.path().join("file"), dir.path().join("link"));
        fs::write(&file, "text").unwrap();
        std::os::unix::fs::symlink("file", &link).unwrap();
        let operation = FileOperation::r#move(&link, &file, Existing::Keep);
        let err = operation.try_quickly().unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&link).unwrap(), "text");
    }

    #[test]
    fn the_case_of_a_name_can_change() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("name"), dir.path().join("Name"));
        fs::write(&from, "text").unwrap();
        let operation = FileOperation::r#move(&from, &to, Existing::Keep);
        assert!(operation.try_quickly().unwrap());
        let entry = fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap();
        assert_eq!(entry.file_name(), "Name");
    }

    #[test]
    fn a_folder_is_not_copied_into_itself() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("inside");
        let copy = FileOperation::copy(dir.path(), &inside, Existing::Replace);
        assert!(copy.perform().is_err());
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
        let operation = FileOperation::r#move(&from, &to, Existing::Keep);
        assert!(!operation.try_quickly().unwrap());
        operation.perform().unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "text");
        assert!(!from.exists());
    }

    #[test]
    fn nothing_is_replaced_without_being_told_to() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        fs::write(&from, "new").unwrap();
        fs::write(&to, "old").unwrap();
        for operation in [
            FileOperation::create(&to, false, Existing::Keep),
            FileOperation::copy(&from, &to, Existing::Keep),
            FileOperation::r#move(&from, &to, Existing::Keep),
        ] {
            let err = operation.perform().unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::AlreadyExists, "{operation:?}");
            assert_eq!(fs::read_to_string(&to).unwrap(), "old");
            assert_eq!(fs::read_to_string(&from).unwrap(), "new");
        }
    }

    #[test]
    fn a_folder_replaces_all_of_another() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        for name in ["copied", "moved"] {
            fs::create_dir_all(&from).unwrap();
            fs::create_dir_all(&to).unwrap();
            fs::write(from.join(name), "").unwrap();
            fs::write(to.join("old"), "").unwrap();
            let operation = if name == "copied" {
                FileOperation::copy(&from, &to, Existing::Replace)
            } else {
                FileOperation::r#move(&from, &to, Existing::Replace)
            };
            operation.perform().unwrap();
            assert!(to.join(name).exists());
            assert!(!to.join("old").exists());
        }
        // Nothing is left of what was set aside.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_folder_is_not_replaced_by_something_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        let inside = folder.join("inside");
        fs::create_dir(&folder).unwrap();
        fs::write(&inside, "text").unwrap();
        let operation = FileOperation::r#move(&inside, &folder, Existing::Replace);
        assert!(operation.perform().is_err());
        assert_eq!(fs::read_to_string(&inside).unwrap(), "text");
    }

    #[test]
    fn missing_folders_are_created() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let run = |operation: FileOperation| operation.perform().unwrap();
        run(FileOperation::create(
            &path("a/b/file"),
            false,
            Existing::Keep,
        ));
        run(FileOperation::copy(
            &path("a/b/file"),
            &path("c/d/file"),
            Existing::Keep,
        ));
        run(FileOperation::r#move(
            &path("c/d/file"),
            &path("e/f/file"),
            Existing::Keep,
        ));
        assert!(path("a/b/file").exists() && path("e/f/file").exists());
        assert!(!path("c/d/file").exists());
    }

    #[cfg(unix)]
    #[test]
    fn deleting_a_link_keeps_what_it_leads_to() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, link) = (dir.path().join("folder"), dir.path().join("link"));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("file"), "").unwrap();
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        FileOperation::delete(&link, true).perform().unwrap();
        assert!(!exists(&link));
        assert!(folder.join("file").exists());
    }
}
