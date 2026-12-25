use std::collections::btree_map::Entry;
use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::path::{Path, PathBuf};

use crate::editor::Action;
use crate::events::{
    DiagnosticsDidChange, DocumentDidChange, DocumentDidClose, LanguageServerInitialized,
};
use crate::{
    Document, DocumentId, Editor, ViewId,
    file_operations::{Existing, FileOperation},
    file_watcher::{ChangeKind, FileWatcher, Watch},
};
use nelix_core::Uri;
use nelix_core::diagnostic::DiagnosticProvider;
use nelix_event::register_hook;
use nelix_lsp::util::generate_transaction_from_edits;
use nelix_lsp::{LanguageServerId, OffsetEncoding, lsp};

use super::Handlers;

pub struct DocumentColorsEvent(pub DocumentId);
pub struct DocumentLinksEvent(pub DocumentId);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SignatureHelpInvoked {
    Automatic,
    Manual,
}

pub enum SignatureHelpEvent {
    Invoked,
    Trigger,
    ReTrigger,
    Cancel,
    RequestComplete { open: bool },
}

/// Tells language servers about changes that other programs make to the files they asked about.
pub(crate) fn watch_files(watcher: &FileWatcher, handler: &nelix_lsp::file_event::Handler) {
    let mut folders = handler.watched_folders();
    let handler = handler.downgrade();
    let subscription = watcher.subscribe(move |changes| {
        let changes = changes.paths.into_iter().map(|(path, kind)| {
            let kind = match kind {
                ChangeKind::Created => lsp::FileChangeType::CREATED,
                ChangeKind::Changed => lsp::FileChangeType::CHANGED,
                ChangeKind::Deleted => lsp::FileChangeType::DELETED,
            };
            (path, kind)
        });
        handler.files_changed_outside(changes.collect());
    });
    // Ends when the handler does.
    tokio::spawn(async move {
        while folders.changed().await.is_ok() {
            let folders = folders.borrow_and_update().clone();
            let watches = folders.into_iter().map(|folder| Watch {
                folder,
                recursive: true,
                root: None,
            });
            subscription.watch(watches.collect());
        }
    });
}

pub struct PullDiagnosticsEvent {
    pub document_id: DocumentId,
}

pub struct PullAllDocumentsDiagnosticsEvent {
    pub language_servers: HashSet<LanguageServerId>,
}

pub struct CodeActionHintEvent {
    pub document_id: DocumentId,
    pub view_id: ViewId,
}

#[derive(Debug)]
pub struct ApplyEditError {
    pub kind: ApplyEditErrorKind,
    pub failed_change_idx: usize,
}

#[derive(Debug)]
pub enum ApplyEditErrorKind {
    DocumentChanged,
    FileNotFound,
    InvalidUrl(nelix_core::uri::UrlConversionError),
    IoError(std::io::Error),
}

/// Whether a create/rename may replace its existing target. Without `overwrite` or
/// `ignore_if_exists` it throws an error and aborts the edit.
fn may_replace(
    path: &Path,
    overwrite: Option<bool>,
    ignore_if_exists: Option<bool>,
) -> Result<bool, ApplyEditErrorKind> {
    match (overwrite, ignore_if_exists) {
        (Some(true), _) => Ok(true),
        (_, Some(true)) => Ok(false),
        _ => {
            let msg = format!("{} already exists", path.display());
            Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, msg).into())
        }
    }
}

impl From<std::io::Error> for ApplyEditErrorKind {
    fn from(err: std::io::Error) -> Self {
        ApplyEditErrorKind::IoError(err)
    }
}

impl From<nelix_core::uri::UrlConversionError> for ApplyEditErrorKind {
    fn from(err: nelix_core::uri::UrlConversionError) -> Self {
        ApplyEditErrorKind::InvalidUrl(err)
    }
}

impl Display for ApplyEditErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplyEditErrorKind::DocumentChanged => f.write_str("document has changed"),
            ApplyEditErrorKind::FileNotFound => f.write_str("file not found"),
            ApplyEditErrorKind::InvalidUrl(err) => f.write_str(&format!("{err}")),
            ApplyEditErrorKind::IoError(err) => f.write_str(&format!("{err}")),
        }
    }
}

/// The state of the open documents when an edit was requested, to tell whether it still fits.
#[derive(Debug, Clone)]
pub struct EditBasis {
    /// The document that the edit was requested for, if it was for one.
    doc: Option<DocumentId>,
    versions: HashMap<DocumentId, i32>,
}

/// A part of a workspace edit.
enum EditStep<'a> {
    Text {
        url: &'a nelix_lsp::Url,
        version: Option<i32>,
        edits: Vec<lsp::TextEdit>,
    },
    Files(&'a lsp::ResourceOp),
}

impl<'a> EditStep<'a> {
    fn text(edit: &'a lsp::TextDocumentEdit) -> Self {
        let edits = edit.edits.iter().map(|edit| match edit {
            lsp::OneOf::Left(edit) => edit.clone(),
            lsp::OneOf::Right(annotated) => annotated.text_edit.clone(),
        });
        Self::Text {
            url: &edit.text_document.uri,
            version: edit.text_document.version,
            edits: edits.collect(),
        }
    }

    fn all(edit: &'a lsp::WorkspaceEdit) -> Vec<Self> {
        match &edit.document_changes {
            Some(lsp::DocumentChanges::Edits(edits)) => edits.iter().map(Self::text).collect(),
            Some(lsp::DocumentChanges::Operations(operations)) => operations
                .iter()
                .map(|operation| match operation {
                    lsp::DocumentChangeOperation::Edit(edit) => Self::text(edit),
                    lsp::DocumentChangeOperation::Op(op) => Self::Files(op),
                })
                .collect(),
            None => {
                let changes = edit.changes.iter().flatten();
                let text = changes.map(|(url, edits)| Self::Text {
                    url,
                    version: None,
                    edits: edits.clone(),
                });
                text.collect()
            }
        }
    }
}

/// Which files will exist after the first steps of an edit.
#[derive(Default)]
struct PlannedFiles(HashMap<PathBuf, bool>);

impl PlannedFiles {
    /// Whether an earlier step moves, creates or deletes the file or a folder that it is in.
    fn is_changed(&self, path: &Path) -> bool {
        path.ancestors().any(|path| self.0.contains_key(path))
    }

    /// `None` if that depends on what is in a folder that an earlier step changes.
    fn exists(&self, path: &Path) -> Option<bool> {
        match self.0.get(path) {
            Some(exists) => Some(*exists),
            None if self.is_changed(path) => None,
            None => Some(path.exists()),
        }
    }

    /// Fails if the operation would, as far as that can be known without doing it.
    fn plan(&mut self, op: &lsp::ResourceOp) -> Result<(), ApplyEditErrorKind> {
        use std::io::{Error, ErrorKind};
        let path = |url| {
            let uri = Uri::try_from(url)?;
            let path = uri.as_path().expect("URIs are valid paths");
            Ok::<_, ApplyEditErrorKind>(nelix_stdx::path::canonicalize(path))
        };
        match op {
            lsp::ResourceOp::Create(op) => {
                let path = path(&op.uri)?;
                let options = op.options.as_ref();
                if self.exists(&path) == Some(true) {
                    may_replace(
                        &path,
                        options.and_then(|options| options.overwrite),
                        options.and_then(|options| options.ignore_if_exists),
                    )?;
                }
                self.0.insert(path, true);
            }
            lsp::ResourceOp::Delete(op) => {
                let path = path(&op.uri)?;
                let is_set = |option: Option<bool>| option.unwrap_or(false);
                let options = op.options.as_ref();
                if self.exists(&path) == Some(false)
                    && std::fs::symlink_metadata(&path).is_err()
                    && !options.is_some_and(|options| is_set(options.ignore_if_not_exists))
                {
                    let message = format!("{} does not exist", path.display());
                    return Err(Error::new(ErrorKind::NotFound, message).into());
                }
                let is_untouched = !self.0.keys().any(|changed| changed.starts_with(&path));
                if is_untouched
                    && !self.is_changed(&path)
                    && !options.is_some_and(|options| is_set(options.recursive))
                    && path.read_dir().is_ok_and(|mut dir| dir.next().is_some())
                {
                    let message = format!("{} is not empty", path.display());
                    return Err(Error::new(ErrorKind::DirectoryNotEmpty, message).into());
                }
                self.0.insert(path, false);
            }
            lsp::ResourceOp::Rename(op) => {
                let (from, to) = (path(&op.old_uri)?, path(&op.new_uri)?);
                let options = op.options.as_ref();
                if self.exists(&to) == Some(true)
                    && !same_file::is_same_file(&from, &to).unwrap_or(false)
                    && !may_replace(
                        &to,
                        options.and_then(|options| options.overwrite),
                        options.and_then(|options| options.ignore_if_exists),
                    )?
                {
                    return Ok(());
                }
                self.0.insert(from, false);
                self.0.insert(to, true);
            }
        }
        Ok(())
    }
}

/// The documents that `edit` changes the text of.
fn edited_documents(edit: &lsp::WorkspaceEdit) -> Vec<&nelix_lsp::Url> {
    match &edit.document_changes {
        Some(lsp::DocumentChanges::Edits(edits)) => {
            edits.iter().map(|edit| &edit.text_document.uri).collect()
        }
        Some(lsp::DocumentChanges::Operations(operations)) => operations
            .iter()
            .filter_map(|operation| match operation {
                lsp::DocumentChangeOperation::Edit(edit) => Some(&edit.text_document.uri),
                lsp::DocumentChangeOperation::Op(_) => None,
            })
            .collect(),
        None => edit.changes.iter().flat_map(HashMap::keys).collect(),
    }
}

impl Editor {
    /// Call this when requesting an edit from a language server, and apply the edit with
    /// [`Editor::apply_edit_for`]. `doc` is the document that the request is about, if any.
    pub fn edit_basis(&self, doc: impl Into<Option<DocumentId>>) -> EditBasis {
        let versions = self.documents().map(|doc| (doc.id(), doc.version()));
        EditBasis {
            doc: doc.into(),
            versions: versions.collect(),
        }
    }

    /// Applies an edit that a language server took its time to send. Changes nothing if the
    /// document it was requested for was closed or changed, or one that it edits was changed.
    pub fn apply_edit_for(
        &mut self,
        basis: &EditBasis,
        offset_encoding: OffsetEncoding,
        edit: &lsp::WorkspaceEdit,
    ) -> Result<(), ApplyEditError> {
        let unchanged = |doc: &Document| match basis.versions.get(&doc.id()) {
            Some(version) => doc.version() == *version,
            // Opened after the request, so the server read it from the disk.
            None => !doc.is_modified(),
        };
        let error = |failed_change_idx| ApplyEditError {
            kind: ApplyEditErrorKind::DocumentChanged,
            failed_change_idx,
        };
        if let Some(doc) = basis.doc
            && !self.document(doc).is_some_and(unchanged)
        {
            return Err(error(0));
        }
        for (i, url) in edited_documents(edit).into_iter().enumerate() {
            let Ok(uri) = Uri::try_from(url) else {
                continue;
            };
            let doc = uri.as_path().and_then(|path| self.document_by_path(path));
            if !doc.is_none_or(unchanged) {
                return Err(error(i));
            }
        }
        self.apply_workspace_edit(offset_encoding, edit)
    }

    /// Opens the document that a workspace edit changes the text of.
    fn open_for_edit(&mut self, url: &nelix_lsp::Url) -> Result<DocumentId, ApplyEditErrorKind> {
        let uri = Uri::try_from(url).inspect_err(|err| log::error!("{err}"))?;
        let path = uri.as_path().expect("URIs are valid paths");
        self.open(path, Action::Load).map_err(|err| {
            let err = format!("failed to open document: {}: {err}", path.display());
            log::error!("{err}");
            self.set_error(err);
            ApplyEditErrorKind::FileNotFound
        })
    }

    /// Fails if an edit was made for another version than `current`.
    fn check_edit_version(
        &mut self,
        url: &nelix_lsp::Url,
        version: Option<i32>,
        current: i32,
    ) -> Result<(), ApplyEditErrorKind> {
        if version.is_none_or(|version| version == current) {
            return Ok(());
        }
        let err = format!("outdated workspace edit for {:?}", url.path());
        log::error!("{err}, expected {current} but got {version:?}");
        self.set_error(err);
        Err(ApplyEditErrorKind::DocumentChanged)
    }

    fn apply_text_edits(
        &mut self,
        url: &nelix_lsp::Url,
        version: Option<i32>,
        text_edits: Vec<lsp::TextEdit>,
        offset_encoding: OffsetEncoding,
    ) -> Result<(), ApplyEditErrorKind> {
        let doc_id = self.open_for_edit(url)?;
        let current = doc_mut!(self, &doc_id).version();
        self.check_edit_version(url, version, current)?;

        // Need to determine a view for apply/append_changes_to_history
        let view_id = self.get_synced_view_id(doc_id);
        let doc = doc_mut!(self, &doc_id);

        let transaction = generate_transaction_from_edits(doc.text(), text_edits, offset_encoding);
        let view = view_mut!(self, view_id);
        doc.apply(&transaction, view.id);
        doc.append_changes_to_history(view);
        Ok(())
    }

    /// Looks for a step that would fail, and opens the documents that will be edited. Adds those
    /// that weren't open yet to `opened`.
    fn check_edit_steps(
        &mut self,
        steps: &[EditStep],
        opened: &mut Vec<DocumentId>,
    ) -> Result<(), ApplyEditError> {
        let mut files = PlannedFiles::default();
        // How much the version of each document will have gone up.
        let mut edits_before: HashMap<DocumentId, i32> = HashMap::new();
        for (i, step) in steps.iter().enumerate() {
            let checked = match step {
                EditStep::Files(op) => files.plan(op),
                EditStep::Text {
                    url,
                    version,
                    edits,
                } => {
                    let path = Uri::try_from(*url).ok();
                    let path = path.as_ref().and_then(Uri::as_path);
                    let path = path.map(nelix_stdx::path::canonicalize);
                    if path.as_ref().is_some_and(|path| files.is_changed(path)) {
                        // There may not be anything to open yet.
                        continue;
                    }
                    let was_open = path.is_some_and(|path| self.document_by_path(path).is_some());
                    self.open_for_edit(url).and_then(|id| {
                        if !was_open {
                            opened.push(id);
                        }
                        let before = edits_before.entry(id).or_default();
                        let current = doc_mut!(self, &id).version() + *before;
                        *before += i32::from(!edits.is_empty());
                        self.check_edit_version(url, *version, current)
                    })
                }
            };
            checked.map_err(|kind| ApplyEditError {
                kind,
                failed_change_idx: i,
            })?;
        }
        Ok(())
    }

    /// Applies an edit from a language server. Nothing changes if a part of it can't be applied,
    /// unless that only turns out while creating, moving or deleting files.
    pub fn apply_workspace_edit(
        &mut self,
        offset_encoding: OffsetEncoding,
        workspace_edit: &lsp::WorkspaceEdit,
    ) -> Result<(), ApplyEditError> {
        log::debug!("workspace edit: {workspace_edit:?}");
        let steps = EditStep::all(workspace_edit);
        let mut opened = Vec::new();
        if let Err(err) = self.check_edit_steps(&steps, &mut opened) {
            for id in opened {
                // Nothing was changed in it.
                let _ = self.close_document(id, true);
            }
            return Err(err);
        }

        for (i, step) in steps.into_iter().enumerate() {
            let applied = match step {
                EditStep::Files(op) => self.apply_document_resource_op(op),
                EditStep::Text {
                    url,
                    version,
                    edits,
                } => self.apply_text_edits(url, version, edits, offset_encoding),
            };
            applied.map_err(|kind| ApplyEditError {
                kind,
                failed_change_idx: i,
            })?;
        }
        Ok(())
    }

    fn apply_document_resource_op(
        &mut self,
        op: &lsp::ResourceOp,
    ) -> Result<(), ApplyEditErrorKind> {
        use lsp::ResourceOp;
        // NOTE: If `Uri` gets another variant than `Path`, the below `expect`s
        // may no longer be valid.
        match op {
            ResourceOp::Create(op) => {
                let uri = Uri::try_from(&op.uri)?;
                let path = uri.as_path().expect("URIs are valid paths");
                let options = op.options.as_ref();
                if !path.exists()
                    || may_replace(
                        path,
                        options.and_then(|o| o.overwrite),
                        options.and_then(|o| o.ignore_if_exists),
                    )?
                {
                    self.run_file_operation(&FileOperation::create(
                        path,
                        false,
                        Existing::Replace,
                    ))?;
                }
            }
            ResourceOp::Delete(op) => {
                let uri = Uri::try_from(&op.uri)?;
                let path = uri.as_path().expect("URIs are valid paths");
                let ignore_if_not_exists = op
                    .options
                    .as_ref()
                    .is_some_and(|options| options.ignore_if_not_exists.unwrap_or(false));
                if ignore_if_not_exists && !path.exists() {
                    return Ok(());
                }
                let recursive = op
                    .options
                    .as_ref()
                    .and_then(|options| options.recursive)
                    .unwrap_or(false);
                self.run_file_operation(&FileOperation::delete(path, recursive))?;
            }
            ResourceOp::Rename(op) => {
                let from_uri = Uri::try_from(&op.old_uri)?;
                let from = from_uri.as_path().expect("URIs are valid paths");
                let to_uri = Uri::try_from(&op.new_uri)?;
                let to = to_uri.as_path().expect("URIs are valid paths");
                let options = op.options.as_ref();
                // A case-only rename on a case-insensitive filesystem
                if !to.exists()
                    || same_file::is_same_file(from, to).unwrap_or(false)
                    || may_replace(
                        to,
                        options.and_then(|o| o.overwrite),
                        options.and_then(|o| o.ignore_if_exists),
                    )?
                {
                    self.run_file_operation(&FileOperation::r#move(from, to, Existing::Replace))?;
                }
            }
        }
        Ok(())
    }

    pub fn handle_lsp_diagnostics(
        &mut self,
        provider: &DiagnosticProvider,
        uri: Uri,
        version: Option<i32>,
        mut diagnostics: Vec<lsp::Diagnostic>,
    ) {
        let doc = self
            .documents
            .values_mut()
            .find(|doc| doc.uri().is_some_and(|u| u == uri));

        if let Some((version, doc)) = version.zip(doc.as_ref())
            && version != doc.version()
        {
            log::info!(
                "Version ({version}) is out of date for {uri:?} (expected ({})), dropping PublishDiagnostic notification",
                doc.version()
            );
            return;
        }

        let mut unchanged_diag_sources = Vec::new();
        if let Some((lang_conf, old_diagnostics)) = doc
            .as_ref()
            .and_then(|doc| Some((doc.language_config()?, self.diagnostics.get(&uri)?)))
        {
            if !lang_conf.persistent_diagnostic_sources.is_empty() {
                // Sort diagnostics first by severity and then by line numbers.
                // Note: The `lsp::DiagnosticSeverity` enum is already defined in decreasing order
                diagnostics.sort_by_key(|d| (d.severity, d.range.start));
            }
            for source in &lang_conf.persistent_diagnostic_sources {
                let new_diagnostics = diagnostics
                    .iter()
                    .filter(|d| d.source.as_ref() == Some(source));
                let old_diagnostics = old_diagnostics
                    .iter()
                    .filter(|(d, d_provider)| {
                        d_provider == provider && d.source.as_ref() == Some(source)
                    })
                    .map(|(d, _)| d);
                if new_diagnostics.eq(old_diagnostics) {
                    unchanged_diag_sources.push(source.clone())
                }
            }
        }

        let diagnostics = diagnostics.into_iter().map(|d| (d, provider.clone()));

        // Insert the original lsp::Diagnostics here because we may have no open document
        // for diagnostic message and so we can't calculate the exact position.
        // When using them later in the diagnostics picker, we calculate them on-demand.
        let diagnostics = match self.diagnostics.entry(uri) {
            Entry::Occupied(o) => {
                let current_diagnostics = o.into_mut();
                // there may entries of other language servers, which is why we can't overwrite the whole entry
                current_diagnostics.retain(|(_, d_provider)| d_provider != provider);
                current_diagnostics.extend(diagnostics);
                current_diagnostics
                // Sort diagnostics first by severity and then by line numbers.
            }
            Entry::Vacant(v) => v.insert(diagnostics.collect()),
        };

        // Sort diagnostics first by severity and then by line numbers.
        // Note: The `lsp::DiagnosticSeverity` enum is already defined in decreasing order
        diagnostics.sort_by_key(|(d, provider)| (d.severity, d.range.start, provider.clone()));

        if let Some(doc) = doc {
            let diagnostic_of_language_server_and_not_in_unchanged_sources =
                |diagnostic: &lsp::Diagnostic, d_provider: &DiagnosticProvider| {
                    d_provider == provider
                        && diagnostic
                            .source
                            .as_ref()
                            .is_none_or(|source| !unchanged_diag_sources.contains(source))
                };
            let diagnostics = Self::doc_diagnostics_with_filter(
                &self.language_servers,
                &self.diagnostics,
                doc,
                diagnostic_of_language_server_and_not_in_unchanged_sources,
            );
            doc.replace_diagnostics(diagnostics, &unchanged_diag_sources, Some(provider));

            let doc = doc.id();
            nelix_event::dispatch(DiagnosticsDidChange { editor: self, doc });
        }
    }

    pub fn execute_lsp_command(&mut self, command: lsp::Command, server_id: LanguageServerId) {
        // the command is executed on the server and communicated back
        // to the client asynchronously using workspace edits
        let Some(future) = self
            .language_server_by_id(server_id)
            .and_then(|server| server.command(command))
        else {
            self.set_error("Language server does not support executing commands");
            return;
        };

        tokio::spawn(async move {
            if let Err(err) = future.await {
                log::error!("Error executing LSP command: {err}");
            }
        });
    }
}

pub fn register_hooks(_handlers: &Handlers) {
    register_hook!(move |event: &mut LanguageServerInitialized<'_>| {
        event.editor.drop_unsupported_roots(event.server_id);
        let Some(language_server) = event.editor.language_server_by_id(event.server_id) else {
            return Ok(());
        };
        language_server.start_document_sync();

        for doc in event
            .editor
            .documents()
            .filter(|doc| doc.supports_language_server(event.server_id))
        {
            let Some(url) = doc.url() else {
                continue;
            };

            let language_id = doc.language_id().map(ToOwned::to_owned).unwrap_or_default();

            language_server.text_document_did_open(url, doc.version(), doc.text(), language_id);
        }

        Ok(())
    });

    register_hook!(move |event: &mut DocumentDidChange<'_>| {
        // Send textDocument/didChange notifications.
        if !event.ghost_transaction {
            for language_server in event.doc.language_servers() {
                language_server.text_document_did_change(
                    event.doc.versioned_identifier(),
                    event.old_text,
                    event.doc.text(),
                    event.changes,
                );
            }
        }

        Ok(())
    });

    register_hook!(move |event: &mut DocumentDidClose<'_>| {
        // Send textDocument/didClose notifications.
        for language_server in event.doc.language_servers() {
            language_server.text_document_did_close(event.doc.identifier());
        }

        Ok(())
    });
}
