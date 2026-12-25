//! Writing a document to its file, and tracking what has been saved.

use std::{
    future::Future,
    io,
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};
use arc_swap::access::DynAccess;
use futures_util::future::BoxFuture;
use nelix_core::{
    Rope,
    encoding::{self, Encoding},
};
use nelix_stdx::{
    FileStamp,
    faccess::{copy_metadata, readonly},
};

use super::{ChangedOnDisk, Document, to_writer};
use crate::DocumentId;

/// Whether the file is in a directory for temporary files, where other programs hand over files
/// to edit.
fn is_temporary(path: &Path) -> bool {
    path.starts_with(std::env::temp_dir())
        || ["/tmp", "/private/tmp", "/var/tmp"]
            .iter()
            .any(|dir| path.starts_with(dir))
}

/// A snapshot of the text of a document that we want to write out to disk
#[derive(Debug, Clone)]
pub struct DocumentSavedEvent {
    pub revision: usize,
    pub stamp: Option<FileStamp>,
    pub encoding: &'static Encoding,
    pub doc_id: DocumentId,
    pub path: PathBuf,
    pub text: Rope,
}

pub type DocumentSavedEventResult = Result<DocumentSavedEvent, anyhow::Error>;

pub type DocumentSavedEventFuture = BoxFuture<'static, DocumentSavedEventResult>;

/// How a save treats changes that other programs made to the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMode {
    /// The editor saves by itself. Neither overwrites changes nor brings back a deleted file.
    Automatic,
    /// Doesn't overwrite changes.
    Careful,
    Force,
}

impl Document {
    pub fn save<P: Into<PathBuf>>(
        &mut self,
        path: Option<P>,
        mode: SaveMode,
    ) -> Result<
        impl Future<Output = Result<DocumentSavedEvent, anyhow::Error>> + 'static + Send,
        anyhow::Error,
    > {
        let path = path.map(|path| path.into());
        self.save_impl(path, mode)

        // futures_util::future::Ready<_>,
    }

    /// The `Document`'s text is encoded according to its encoding and written to the file located
    /// at its `path()`.
    fn save_impl(
        &mut self,
        path: Option<PathBuf>,
        mode: SaveMode,
    ) -> Result<
        impl Future<Output = Result<DocumentSavedEvent, anyhow::Error>> + 'static + Send,
        anyhow::Error,
    > {
        log::debug!(
            "submitting save of doc '{:?}'",
            self.path().map(|path| path.to_string_lossy())
        );

        let force = mode == SaveMode::Force;

        // we clone and move text + path into the future so that we asynchronously save the current
        // state without blocking any further edits.
        let text = self.text().clone();

        if self.lossy_decode && !force {
            bail!(
                "invalid {} bytes were replaced with U+FFFD; use :w! to save anyway",
                self.encoding.name()
            );
        }

        let path = match path {
            Some(path) => nelix_stdx::path::canonicalize(path),
            None => {
                if self.path.is_none() {
                    bail!("Can't save with no path set!");
                }
                self.path.as_ref().unwrap().clone()
            }
        };

        let identifier = self.path().map(|_| self.identifier());
        let language_servers: Vec<_> = self.language_servers.values().cloned().collect();

        // mark changes up to now as saved
        let current_rev = self.get_current_revision();
        let doc_id = self.id();
        let atomic_save = self.config.load().atomic_save;

        let encoding_with_bom_info = (self.encoding, self.has_bom);
        // Saving to another path says nothing about the current file.
        let disk = (self.path.as_ref() == Some(&path)).then(|| self.disk.clone());
        let name = self.display_name().into_owned();

        // We encode the file according to the `Document`'s encoding.
        let future = async move {
            use tokio::fs;
            let _access = match &disk {
                Some(disk) => Some(disk.access().await),
                None => None,
            };
            // Find unmappable characters before the file is truncated. UTF-8 and UTF-16 can
            // encode any character.
            if encoding_with_bom_info.0.output_encoding() != encoding::UTF_8 {
                to_writer(&mut tokio::io::sink(), encoding_with_bom_info, &text).await?;
            }
            if let Some(parent) = path.parent()
                && !parent.exists()
            {
                if force {
                    std::fs::DirBuilder::new().recursive(true).create(parent)?;
                } else {
                    bail!(
                        "can't save file, parent directory does not exist (use :w! to create it)"
                    );
                }
            }

            // Protect against overwriting changes made externally
            if let Some(disk) = disk.clone().filter(|_| !force) {
                let automatic = mode == SaveMode::Automatic;
                let path = path.clone();
                let changed =
                    tokio::task::spawn_blocking(move || disk.is_changed(&path, automatic)).await?;
                if changed.context("can't tell whether another program changed the file")? {
                    bail!(ChangedOnDisk {
                        doc_id,
                        name,
                        automatic,
                    });
                }
            }
            let write_path = tokio::fs::read_link(&path)
                .await
                .ok()
                .and_then(|p| {
                    if p.is_relative() {
                        path.parent().map(|parent| parent.join(p))
                    } else {
                        Some(p)
                    }
                })
                .unwrap_or_else(|| path.clone());

            if readonly(&write_path) {
                bail!(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Path is read only"
                ));
            }

            // Assume it is a hardlink to prevent data loss if the metadata cant be read (e.g. on certain Windows configurations)
            let is_hardlink = nelix_stdx::faccess::hardlink_count(&write_path).unwrap_or(2) > 1;
            let is_symlink = match tokio::fs::symlink_metadata(&write_path).await {
                Ok(meta) => meta.is_symlink(),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
                Err(err) => return Err(err.into()),
            };
            // A new file would belong to the current user, and `crontab -e` and similar programs
            // only accept their temporary file if it is edited in place.
            let must_copy = is_hardlink
                || is_symlink
                || nelix_stdx::faccess::is_owned_by_other_user(&write_path)
                || is_temporary(&write_path);
            let backup = if path.exists() && atomic_save {
                let path_ = write_path.clone();
                // hacks: we use tempfile to handle the complex task of creating
                // non clobbered temporary path for us we don't want
                // the whole automatically delete path on drop thing
                // since the path doesn't exist yet, we just want
                // the path
                tokio::task::spawn_blocking(move || -> Option<PathBuf> {
                    let mut builder = tempfile::Builder::new();
                    builder.prefix(path_.file_name()?).suffix(".bck");

                    let backup_path = if must_copy {
                        builder
                            .make_in(path_.parent()?, |backup| std::fs::copy(&path_, backup))
                            .ok()?
                            .into_temp_path()
                    } else {
                        builder
                            .make_in(path_.parent()?, |backup| std::fs::rename(&path_, backup))
                            .ok()?
                            .into_temp_path()
                    };

                    backup_path.keep().ok()
                })
                .await
                .ok()
                .flatten()
            } else {
                None
            };

            let write_result: anyhow::Result<_> = async {
                let mut dst = tokio::fs::File::create(&write_path).await?;
                to_writer(&mut dst, encoding_with_bom_info, &text).await?;
                // Ignore ENOTSUP/EOPNOTSUPP (Operation not supported) errors from sync_all()
                // This is known to occur on SMB filesystems on macOS where fsync is not supported
                match dst.sync_all().await {
                    Ok(_) => (),
                    Err(err) if err.kind() == io::ErrorKind::Unsupported => (),
                    // Some extra OS errors are thrown on macOS for example if fsync is not
                    // available for this filesystem. NOTE: on macOS, ENOTSUP and EOPNOTSUPP are
                    // not the same code, so we need to suppress the unreachable_patterns lint on
                    // Unix generally.
                    #[allow(unreachable_patterns)]
                    #[cfg(unix)]
                    Err(err)
                        if matches!(err.raw_os_error(), Some(libc::ENOTSUP | libc::EOPNOTSUPP)) => {
                    }
                    Err(err) => return Err(err.into()),
                }
                Ok(())
            }
            .await;

            if let Some(backup) = backup {
                if must_copy {
                    let mut delete = true;
                    if write_result.is_err() {
                        // Restore backup
                        let _ = tokio::fs::copy(&backup, &write_path).await.map_err(|e| {
                            delete = false;
                            log::error!("Failed to restore backup on write failure: {e}")
                        });
                    }

                    if delete {
                        // Delete backup
                        let _ = tokio::fs::remove_file(backup)
                            .await
                            .map_err(|e| log::error!("Failed to remove backup file on write: {e}"));
                    }
                } else if write_result.is_err() {
                    // restore backup
                    let _ = tokio::fs::rename(&backup, &write_path)
                        .await
                        .map_err(|e| log::error!("Failed to restore backup on write failure: {e}"));
                } else {
                    // copy metadata and delete backup
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = copy_metadata(&backup, &write_path)
                            .map_err(|e| log::error!("Failed to copy metadata on write: {e}"));
                        let _ = std::fs::remove_file(backup)
                            .map_err(|e| log::error!("Failed to remove backup file on write: {e}"));
                    })
                    .await;
                }
            }

            write_result?;

            // Only now, because copying the metadata changes it.
            let stamp = fs::metadata(&path)
                .await
                .ok()
                .map(|it| FileStamp::from(&it));
            if let Some(disk) = &disk {
                disk.set_known(stamp, text.clone(), encoding_with_bom_info.0);
            }

            let event = DocumentSavedEvent {
                revision: current_rev,
                stamp,
                encoding: encoding_with_bom_info.0,
                doc_id,
                path,
                text: text.clone(),
            };

            for language_server in language_servers {
                if !language_server.is_initialized() {
                    continue;
                }
                if let Some(id) = identifier.clone() {
                    language_server.text_document_did_save(id, &text);
                }
            }

            Ok(event)
        };

        Ok(future)
    }

    /// If there are unsaved modifications.
    pub fn is_modified(&self) -> bool {
        let history = self.history.take();
        let current_revision = history.current_revision();
        self.history.set(history);
        log::debug!(
            "id {} modified - last saved: {}, current: {}",
            self.id,
            self.last_saved_revision,
            current_revision
        );
        current_revision != self.last_saved_revision || !self.changes.is_empty()
    }

    /// Save modifications to history, and so [`Self::is_modified`] will return false.
    pub fn reset_modified(&mut self) {
        let history = self.history.take();
        let current_revision = history.current_revision();
        self.history.set(history);
        self.last_saved_revision = current_revision;
    }

    /// Notes that a save has succeeded.
    pub(crate) fn mark_saved(&mut self, event: &DocumentSavedEvent) {
        log::debug!(
            "doc {} revision updated {} -> {}",
            self.id,
            self.last_saved_revision,
            event.revision
        );
        self.last_saved_revision = event.revision;
        self.lossy_decode = false;
    }

    /// Get the document's latest saved revision.
    pub fn get_last_saved_revision(&mut self) -> usize {
        self.last_saved_revision
    }
}
