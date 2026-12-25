use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Weak,
};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use nelix_stdx::FileStamp;
use tokio::sync::{mpsc, watch};

use crate::{Client, LanguageServerId, lsp};

enum Event {
    FileChanged {
        path: PathBuf,
    },
    ChangedOutside(Vec<(PathBuf, lsp::FileChangeType)>),
    Register {
        client_id: LanguageServerId,
        client: Weak<Client>,
        registration_id: String,
        options: lsp::DidChangeWatchedFilesRegistrationOptions,
    },
    Unregister {
        client_id: LanguageServerId,
        registration_id: String,
    },
    RemoveClient {
        client_id: LanguageServerId,
    },
}

#[derive(Default)]
struct ClientState {
    client: Weak<Client>,
    registered: HashMap<String, Patterns>,
}

/// What a server wants to hear about.
#[derive(Default)]
struct Patterns {
    /// Matched against the whole path.
    absolute: GlobSet,
    /// Matched against the path within a folder.
    relative: Vec<(PathBuf, GlobSet)>,
}

impl Patterns {
    fn new(watchers: Vec<lsp::FileSystemWatcher>) -> Result<Self, globset::Error> {
        let mut absolute = GlobSetBuilder::new();
        let mut relative: HashMap<PathBuf, GlobSetBuilder> = HashMap::new();
        for watcher in watchers {
            match watcher.glob_pattern {
                lsp::GlobPattern::String(pattern) => {
                    if let Ok(glob) = GlobBuilder::new(&pattern).build() {
                        absolute.add(glob);
                    }
                }
                lsp::GlobPattern::Relative(pattern) => {
                    let base = match pattern.base_uri {
                        lsp::OneOf::Left(folder) => folder.uri,
                        lsp::OneOf::Right(uri) => uri,
                    };
                    if let Ok(base) = base.to_file_path()
                        && let Ok(glob) = GlobBuilder::new(&pattern.pattern).build()
                    {
                        relative
                            .entry(base)
                            .or_insert_with(GlobSetBuilder::new)
                            .add(glob);
                    }
                }
            }
        }
        let relative = relative
            .into_iter()
            .map(|(base, globs)| Ok((base, globs.build()?)));
        Ok(Self {
            absolute: absolute.build()?,
            relative: relative.collect::<Result<_, _>>()?,
        })
    }

    fn match_path(&self, path: &Path) -> bool {
        self.absolute.is_match(path)
            || self.relative.iter().any(|(base, globs)| {
                path.strip_prefix(base)
                    .is_ok_and(|inside| globs.is_match(inside))
            })
    }
}

/// The Handler uses a dedicated tokio task to respond to file change events by
/// forwarding changes to LSPs that have registered for notifications with a
/// matching glob.
///
/// When an LSP registers for the DidChangeWatchedFiles notification, the
/// Handler is notified by sending the registration details in addition to a
/// weak reference to the LSP client. This is done so that the Handler can have
/// access to the client without preventing the client from being dropped if it
/// is closed and the Handler isn't properly notified.
#[derive(Clone, Debug)]
pub struct Handler {
    tx: mpsc::UnboundedSender<Event>,
    folders: watch::Receiver<BTreeSet<PathBuf>>,
}

/// Doesn't keep the handler running.
pub struct WeakHandler(mpsc::WeakUnboundedSender<Event>);

impl WeakHandler {
    /// Passes on changes that were made by other programs. Changes that the editor has already
    /// reported with [`Handler::file_changed`] are left out.
    pub fn files_changed_outside(&self, changes: Vec<(PathBuf, lsp::FileChangeType)>) {
        if let Some(tx) = self.0.upgrade() {
            let _ = tx.send(Event::ChangedOutside(changes));
        }
    }
}

impl Default for Handler {
    fn default() -> Self {
        Self::new()
    }
}

impl Handler {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let (folders_tx, folders) = watch::channel(BTreeSet::new());
        tokio::spawn(run(rx, folders_tx));
        Self { tx, folders }
    }

    pub fn downgrade(&self) -> WeakHandler {
        WeakHandler(self.tx.downgrade())
    }

    /// The folders where servers want to hear about changes, whoever makes them.
    pub fn watched_folders(&self) -> watch::Receiver<BTreeSet<PathBuf>> {
        self.folders.clone()
    }

    pub fn register(
        &self,
        client_id: LanguageServerId,
        client: Weak<Client>,
        registration_id: String,
        options: lsp::DidChangeWatchedFilesRegistrationOptions,
    ) {
        let _ = self.tx.send(Event::Register {
            client_id,
            client,
            registration_id,
            options,
        });
    }

    pub fn unregister(&self, client_id: LanguageServerId, registration_id: String) {
        let _ = self.tx.send(Event::Unregister {
            client_id,
            registration_id,
        });
    }

    pub fn file_changed(&self, path: PathBuf) {
        let _ = self.tx.send(Event::FileChanged { path });
    }

    pub fn remove_client(&self, client_id: LanguageServerId) {
        let _ = self.tx.send(Event::RemoveClient { client_id });
    }
}

/// Which version of each file the servers were last told about.
#[derive(Default)]
struct Reported(HashMap<PathBuf, Option<FileStamp>>);

impl Reported {
    /// Notes the current version of a file and returns it, and whether it was reported before.
    fn update(&mut self, path: &Path) -> (Option<FileStamp>, bool) {
        /// Forgetting them only means that a server hears of a change twice.
        const MAX: usize = 10_000;
        if self.0.len() >= MAX {
            self.0.clear();
        }
        let stamp = FileStamp::of(path);
        let before = self.0.insert(path.to_owned(), stamp);
        (stamp, before == Some(stamp))
    }
}

async fn run(mut rx: mpsc::UnboundedReceiver<Event>, folders: watch::Sender<BTreeSet<PathBuf>>) {
    let mut state: HashMap<LanguageServerId, ClientState> = HashMap::new();
    let mut reported = Reported::default();
    while let Some(event) = rx.recv().await {
        match event {
            Event::FileChanged { path } => {
                let (stamp, _) = reported.update(&path);
                // Folders have no stamp.
                let kind = if stamp.is_none() && !path.exists() {
                    lsp::FileChangeType::DELETED
                } else {
                    lsp::FileChangeType::CHANGED
                };
                send(&mut state, &[(path, kind)]);
            }
            Event::ChangedOutside(mut changes) => {
                changes.retain(|(path, kind)| {
                    let (stamp, known) = reported.update(path);
                    // What happened inside a folder is reported for each file.
                    !known && (stamp.is_some() || *kind == lsp::FileChangeType::DELETED)
                });
                send(&mut state, &changes);
            }
            Event::Register {
                client_id,
                client,
                registration_id,
                options: ops,
            } => {
                log::debug!(
                    "Registering didChangeWatchedFiles for client '{client_id}' with id '{registration_id}'"
                );

                let entry = state.entry(client_id).or_default();
                entry.client = client;
                match Patterns::new(ops.watchers) {
                    Ok(patterns) => {
                        entry.registered.insert(registration_id, patterns);
                    }
                    Err(err) => {
                        // Remove any old state for that registration id and
                        // remove the entire client if it's now empty.
                        entry.registered.remove(&registration_id);
                        if entry.registered.is_empty() {
                            state.remove(&client_id);
                        }
                        log::warn!("Unable to build globset for LSP didChangeWatchedFiles {err}")
                    }
                }
            }
            Event::Unregister {
                client_id,
                registration_id,
            } => {
                log::debug!(
                    "Unregistering didChangeWatchedFiles with id '{registration_id}' for client '{client_id}'"
                );
                if let Some(client_state) = state.get_mut(&client_id) {
                    client_state.registered.remove(&registration_id);
                    if client_state.registered.is_empty() {
                        state.remove(&client_id);
                    }
                }
            }
            Event::RemoveClient { client_id } => {
                log::debug!("Removing LSP client: {client_id}");
                state.remove(&client_id);
            }
        }

        // Servers can get more folders at any time.
        let wanted = wanted_folders(&state);
        folders.send_if_modified(|folders| {
            let changed = *folders != wanted;
            *folders = wanted;
            changed
        });
    }
}

fn wanted_folders(state: &HashMap<LanguageServerId, ClientState>) -> BTreeSet<PathBuf> {
    let mut folders = BTreeSet::new();
    for client_state in state.values() {
        if let Some(client) = client_state.client.upgrade() {
            folders.extend(client.folders());
        }
        for patterns in client_state.registered.values() {
            folders.extend(patterns.relative.iter().map(|(base, _)| base.clone()));
        }
    }
    folders
}

fn send(
    state: &mut HashMap<LanguageServerId, ClientState>,
    changes: &[(PathBuf, lsp::FileChangeType)],
) {
    state.retain(|id, client_state| {
        let patterns = &client_state.registered;
        let changes: Vec<_> = changes
            .iter()
            .filter(|(path, _)| patterns.values().any(|it| it.match_path(path)))
            .filter_map(|(path, typ)| {
                let uri = lsp::Url::from_file_path(path).ok()?;
                Some(lsp::FileEvent { uri, typ: *typ })
            })
            .collect();
        if changes.is_empty() {
            return true;
        }
        let Some(client) = client_state.client.upgrade() else {
            log::warn!("LSP client was dropped: {id}");
            return false;
        };
        log::debug!(
            "Sending didChangeWatchedFiles notification to client '{}'",
            client.name()
        );
        client.did_change_watched_files(changes);
        true
    });
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn patterns_can_be_relative_to_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let base = lsp::Url::from_file_path(dir.path()).unwrap();
        let watcher = |glob_pattern| lsp::FileSystemWatcher {
            glob_pattern,
            kind: None,
        };
        let patterns = Patterns::new(vec![
            watcher(lsp::GlobPattern::String("**/*.toml".to_owned())),
            watcher(lsp::GlobPattern::Relative(lsp::RelativePattern {
                base_uri: lsp::OneOf::Right(base),
                pattern: "src/**/*.rs".to_owned(),
            })),
        ])
        .unwrap();
        let matches = |path: &str| patterns.match_path(&dir.path().join(path));
        assert!(matches("src/a/b.rs"));
        assert!(matches("other/a.toml"));
        assert!(!matches("other/a.rs"));
        assert!(!patterns.match_path(&dir.path().with_extension("else").join("src/b.rs")));
    }

    #[test]
    fn a_version_is_reported_once() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut reported = Reported::default();
        assert!(!reported.update(file.path()).1);
        assert!(reported.update(file.path()).1);
        std::fs::write(file.path(), "text").unwrap();
        assert!(!reported.update(file.path()).1);
        let path = file.path().to_owned();
        drop(file);
        assert_eq!(reported.update(&path), (None, false));
    }
}
