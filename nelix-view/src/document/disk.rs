//! The file behind a document, and what other programs do to it.

use std::{
    fs::File,
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

use nelix_core::{Rope, Transaction, diff::compare_ropes, encoding::Encoding};
use nelix_stdx::{FileStamp, faccess::readonly};
use parking_lot::Mutex;

use super::{Document, from_reader};
use crate::{DocumentId, Editor, ViewId};

/// How a document relates to its file, apart from unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskStatus {
    InStep,
    /// The file changed while the document had unsaved changes.
    Conflict,
    /// The file was deleted or moved away. Saving creates it again.
    Deleted,
}

/// A save was refused because the file has changes that the editor doesn't know of.
#[derive(Debug, thiserror::Error)]
#[error("'{name}' was changed by another program, use :w! to overwrite")]
pub struct ChangedOnDisk {
    pub doc_id: DocumentId,
    pub name: String,
    /// Whether the editor saved by itself.
    pub automatic: bool,
}

/// What a file contains.
#[derive(Debug, Clone)]
pub struct DiskContents {
    pub text: Rope,
    pub has_bom: bool,
    pub lossy_decode: bool,
    pub stamp: FileStamp,
}

impl DiskContents {
    /// Reads a file, or returns `None` if there isn't one.
    pub(super) fn read(path: &Path, encoding: &'static Encoding) -> io::Result<Option<Self>> {
        // If the file changes meanwhile, its stamp must be from before.
        let Some(stamp) = FileStamp::of(path) else {
            return Ok(None);
        };
        let mut file = match File::open(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let (text, _, has_bom, lossy_decode) = from_reader(&mut file, Some(encoding))?;
        Ok(Some(Self {
            text,
            has_bom,
            lossy_decode,
            stamp,
        }))
    }
}

/// The version of the file that the document was last in step with.
#[derive(Debug, Clone)]
struct Known {
    /// `None` if there was no file.
    stamp: Option<FileStamp>,
    /// Whether the file could have changed since without getting another stamp.
    recent: bool,
    text: Rope,
    encoding: &'static Encoding,
    deleted: bool,
    /// What the file contains instead, if the document has unsaved changes.
    conflict: Option<DiskContents>,
    /// Increases when any of this changes, to recognize outdated results.
    generation: u64,
}

/// Shared by a document and the tasks that save and check its file. The document gets a new one
/// when its path changes.
#[derive(Debug)]
pub struct DiskFile {
    created: SystemTime,
    known: Mutex<Known>,
    /// Held while saving or checking, so that a half finished save doesn't look like a change.
    access: Arc<tokio::sync::Mutex<()>>,
}

pub(super) type Access = tokio::sync::OwnedMutexGuard<()>;

impl DiskFile {
    pub(super) fn new(
        stamp: Option<FileStamp>,
        text: Rope,
        encoding: &'static Encoding,
    ) -> Arc<Self> {
        Arc::new(Self {
            created: SystemTime::now(),
            known: Mutex::new(Known {
                stamp,
                recent: stamp.is_some_and(|stamp| stamp.is_recent()),
                text,
                encoding,
                deleted: false,
                conflict: None,
                generation: next_generation(),
            }),
            access: Arc::default(),
        })
    }

    /// When the document was opened, or got its path.
    pub fn created(&self) -> SystemTime {
        self.created
    }

    pub(super) fn text(&self) -> Rope {
        self.known.lock().text.clone()
    }

    pub(super) async fn access(&self) -> Access {
        self.access.clone().lock_owned().await
    }

    pub(crate) fn set_known(
        &self,
        stamp: Option<FileStamp>,
        text: Rope,
        encoding: &'static Encoding,
    ) {
        *self.known.lock() = Known {
            stamp,
            recent: stamp.is_some_and(|stamp| stamp.is_recent()),
            text,
            encoding,
            deleted: false,
            conflict: None,
            generation: next_generation(),
        };
    }

    /// Whether another program has changed the file. A file that is gone only counts if
    /// `automatic`: when asked to save, the editor creates it again.
    pub(super) fn is_changed(&self, path: &Path, automatic: bool) -> io::Result<bool> {
        let known = self.known.lock().clone();
        let stamp = FileStamp::of(path);
        if stamp.is_none() {
            return Ok(automatic && (known.stamp.is_some() || known.deleted));
        }
        if stamp == known.stamp && !known.recent {
            return Ok(false);
        }
        let contents = DiskContents::read(path, known.encoding)?;
        Ok(contents.is_some_and(|contents| contents.text != known.text))
    }

    /// Looks for changes by other programs. This blocks, and waits for a save to finish.
    ///
    /// With `if_idle` it gives up if the file is being accessed. That may be a check that got
    /// stuck on a network drive, and more of them wouldn't help.
    pub fn check(self: &Arc<Self>, path: &Path, if_idle: bool) -> Option<DiskChange> {
        let access = match self.access.clone().try_lock_owned() {
            Ok(access) => access,
            Err(_) if if_idle => return None,
            Err(_) => self.access.clone().blocking_lock_owned(),
        };
        let found = self.look(path);
        drop(access);
        let (found, generation) = match found {
            Ok(found) => found?,
            Err(err) => {
                log::debug!("can't read {}: {err}", path.display());
                return None;
            }
        };
        Some(DiskChange {
            file: self.clone(),
            readonly: readonly(path),
            found,
            generation,
        })
    }

    fn look(&self, path: &Path) -> io::Result<Option<(Found, u64)>> {
        let known = self.known.lock().clone();
        let result = |found| Ok(Some((found, known.generation)));
        let Some(stamp) = FileStamp::of(path) else {
            return if known.stamp.is_some() || known.conflict.is_some() {
                result(Found::Nothing)
            } else {
                Ok(None)
            };
        };
        let seen = known.conflict.as_ref().map(|it| it.stamp).or(known.stamp);
        if seen == Some(stamp) && !known.recent {
            return Ok(None);
        }
        let Some(contents) = DiskContents::read(path, known.encoding)? else {
            return Ok(None);
        };
        if contents.text == known.text {
            if known.stamp == Some(contents.stamp) && known.conflict.is_none() {
                let mut current = self.known.lock();
                if current.generation == known.generation {
                    current.recent = contents.stamp.is_recent();
                }
                return Ok(None);
            }
            return result(Found::Same(contents.stamp));
        }
        let changes = compare_ropes(&known.text, &contents.text);
        result(Found::Contents(Box::new((contents, changes))))
    }
}

fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug)]
enum Found {
    Nothing,
    /// The text that the document was last in step with, though the metadata differs.
    Same(FileStamp),
    /// Another text, and the changes from the one that the document was last in step with.
    Contents(Box<(DiskContents, Transaction)>),
}

/// What [`DiskFile::check`] found. Pass it to [`Editor::follow_disk`].
#[derive(Debug)]
pub struct DiskChange {
    file: Arc<DiskFile>,
    readonly: bool,
    found: Found,
    generation: u64,
}

impl DiskChange {
    /// Whether the file is gone. Some programs delete a file for a moment while they save it.
    pub fn is_deletion(&self) -> bool {
        matches!(self.found, Found::Nothing)
    }
}

/// What became of a document after a [`DiskChange`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followed {
    Nothing,
    Reloaded,
    Conflict,
    Deleted,
    /// The document changed in the meantime, so its file has to be checked again.
    Outdated,
}

impl Document {
    pub fn disk_file(&self) -> &Arc<DiskFile> {
        &self.disk
    }

    pub fn disk_status(&self) -> DiskStatus {
        let known = self.disk.known.lock();
        if known.conflict.is_some() {
            DiskStatus::Conflict
        } else if known.deleted {
            DiskStatus::Deleted
        } else {
            DiskStatus::InStep
        }
    }

    /// A short mark for documents that differ from their file, or an empty string.
    pub fn disk_mark(&self) -> &'static str {
        match self.disk_status() {
            DiskStatus::Conflict => "[conflict]",
            DiskStatus::Deleted => "[deleted]",
            DiskStatus::InStep if self.is_modified() => "[+]",
            DiskStatus::InStep => "",
        }
    }

    /// The editor itself deleted the file.
    pub(crate) fn file_was_deleted(&mut self) {
        let mut known = self.disk.known.lock();
        known.stamp = None;
        known.deleted = true;
        known.conflict = None;
        known.generation = next_generation();
    }

    /// What the file contains, if that conflicts with unsaved changes.
    pub fn conflict(&self) -> Option<DiskContents> {
        self.disk.known.lock().conflict.clone()
    }

    /// Settles a conflict in favor of the document, so that it can be saved.
    pub fn keep_over_conflict(&mut self) {
        if let Some(contents) = self.conflict() {
            self.disk
                .set_known(Some(contents.stamp), contents.text, self.encoding);
        }
    }

    pub(super) fn in_step_with(&mut self, contents: DiskContents) {
        self.has_bom = contents.has_bom;
        self.lossy_decode = contents.lossy_decode;
        self.disk
            .set_known(Some(contents.stamp), contents.text, self.encoding);
    }
}

impl Editor {
    /// Brings a document in step with its file, unless that would lose unsaved changes.
    pub fn follow_disk(&mut self, doc_id: DocumentId, change: DiskChange) -> Followed {
        let Some(doc) = self.documents.get_mut(&doc_id) else {
            return Followed::Nothing;
        };
        if !Arc::ptr_eq(&doc.disk, &change.file) {
            // It has another path now, and that is checked separately.
            return Followed::Nothing;
        }
        let known = doc.disk.known.lock().clone();
        if known.generation != change.generation {
            return Followed::Outdated;
        }

        match change.found {
            Found::Nothing => {
                doc.file_was_deleted();
                Followed::Deleted
            }
            Found::Same(stamp) => {
                doc.disk.set_known(Some(stamp), known.text, known.encoding);
                doc.readonly = change.readonly;
                Followed::Nothing
            }
            Found::Contents(found) => {
                let (contents, changes) = *found;
                doc.readonly = change.readonly;
                if *doc.text() == contents.text {
                    // The same change was made in both places.
                    doc.in_step_with(contents);
                    doc.reset_modified();
                    return Followed::Nothing;
                }
                if doc.is_modified() {
                    let mut known = doc.disk.known.lock();
                    let already =
                        known.conflict.as_ref().map(|it| &it.text) == Some(&contents.text);
                    known.recent = contents.stamp.is_recent();
                    known.conflict = Some(contents);
                    known.deleted = false;
                    known.generation = next_generation();
                    return if already {
                        Followed::Nothing
                    } else {
                        Followed::Conflict
                    };
                }
                let changes = if *doc.text() == known.text {
                    changes
                } else {
                    compare_ropes(doc.text(), &contents.text)
                };
                self.replace_with_disk(doc_id, contents, &changes);
                Followed::Reloaded
            }
        }
    }

    /// Settles a conflict in favor of the file. This can be undone.
    pub fn reload_conflict(&mut self, doc_id: DocumentId) {
        let Some(doc) = self.document(doc_id) else {
            return;
        };
        if let Some(contents) = doc.conflict() {
            let changes = compare_ropes(doc.text(), &contents.text);
            self.replace_with_disk(doc_id, contents, &changes);
        }
    }

    fn replace_with_disk(
        &mut self,
        doc_id: DocumentId,
        contents: DiskContents,
        changes: &Transaction,
    ) {
        let scrolloff = self.config().scrolloff;
        let view_id = self.get_synced_view_id(doc_id);
        let doc = doc_mut!(self, &doc_id);
        doc.replace_with(view_mut!(self, view_id), contents, changes);

        let view_ids: Vec<ViewId> = doc.selections().keys().copied().collect();
        for view_id in view_ids {
            let view = view_mut!(self, view_id);
            if view.doc == doc_id {
                view.ensure_cursor_in_view(doc, scrolloff);
            }
        }
    }
}

#[cfg(test)]
mod test {
    use std::fs;

    use nelix_core::encoding::UTF_8;

    use super::*;

    fn open(path: &Path) -> Arc<DiskFile> {
        let contents = DiskContents::read(path, UTF_8).unwrap();
        let (stamp, text) = contents.map_or((None, Rope::new()), |it| (Some(it.stamp), it.text));
        DiskFile::new(stamp, text, UTF_8)
    }

    fn touch(path: &Path) {
        let time = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    }

    #[test]
    fn a_changed_time_alone_is_no_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        fs::write(&path, "text").unwrap();
        let file = open(&path);
        assert!(file.check(&path, false).is_none());

        touch(&path);
        let change = file.check(&path, false).unwrap();
        assert!(matches!(change.found, Found::Same(_)));
        assert!(!file.is_changed(&path, false).unwrap());
    }

    #[test]
    fn a_change_right_after_reading_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        fs::write(&path, "one").unwrap();
        let file = open(&path);
        // The same length, and maybe the same time.
        fs::write(&path, "two").unwrap();
        let change = file.check(&path, false).unwrap();
        assert!(matches!(change.found, Found::Contents(_)));
        assert!(file.is_changed(&path, false).unwrap());
    }

    #[test]
    fn a_deleted_file_only_stops_automatic_saves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        assert!(!open(&path).is_changed(&path, true).unwrap(), "a new file");

        fs::write(&path, "text").unwrap();
        let file = open(&path);
        fs::remove_file(&path).unwrap();
        assert!(file.check(&path, false).unwrap().is_deletion());
        assert!(!file.is_changed(&path, false).unwrap());
        assert!(file.is_changed(&path, true).unwrap());
    }

    #[test]
    fn a_periodic_check_does_not_wait() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        fs::write(&path, "one").unwrap();
        let file = open(&path);
        fs::write(&path, "three").unwrap();
        let access = file.access.clone().try_lock_owned().unwrap();
        assert!(file.check(&path, true).is_none());
        drop(access);
        assert!(file.check(&path, true).is_some());
    }
}
