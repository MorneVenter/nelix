//! Reads folders and git's view of them for the file tree, and follows changes to them.
//!
//! The watcher tells of most changes at once. Because it can miss some, everything is also read
//! again when the terminal gains focus and now and then, but only while the tree is shown.

use std::{
    collections::HashSet,
    future::pending,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use nelix_event::register_hook;
use nelix_vcs::DiffProviderRegistry;
use nelix_view::{
    Editor,
    events::{ConfigDidChange, DocumentFocusLost},
    file_tree::{
        git::{Changes, find_changes},
        listing::{Contents, read_all, read_folder},
    },
    file_watcher::{FileChanges, FileWatcher, Subscription, Watch},
    handlers::{Handlers, file_tree::FileTreeEvent},
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::{JoinHandle, spawn_blocking},
    time::{Instant, MissedTickBehavior, interval, sleep_until},
};

use crate::{
    job,
    ui::{EditorView, FileTreePanel},
};

/// How often to look for changes that the watcher missed.
const INTERVAL: Duration = Duration::from_secs(5);

pub(super) fn spawn(watcher: &FileWatcher) -> UnboundedSender<FileTreeEvent> {
    let (events, receiver) = unbounded_channel();
    let weak = events.downgrade();
    let subscription = watcher.subscribe(move |changes| {
        if let Some(events) = weak.upgrade() {
            let _ = events.send(FileTreeEvent::Changed(changes));
        }
    });
    let service = Service {
        subscription,
        shown: None,
        git: Git::default(),
    };
    tokio::spawn(service.run(receiver));
    events
}

pub(super) fn register_hooks(_handlers: &Handlers) {
    register_hook!(move |event: &mut DocumentFocusLost<'_>| {
        if event.editor.tree.sidebar_area().is_some() {
            tokio::spawn(update(|tree, editor| tree.follow_document(editor)));
        }
        Ok(())
    });

    register_hook!(move |event: &mut ConfigDidChange<'_>| {
        if event.old.file_tree_position != event.new.file_tree_position {
            tokio::spawn(update(|tree, editor| tree.make_room(editor)));
        }
        Ok(())
    });
}

async fn update(change: impl FnOnce(&mut FileTreePanel, &mut Editor) + Send + 'static) {
    job::dispatch(move |editor, compositor| {
        if let Some(view) = compositor.find::<EditorView>() {
            change(&mut view.file_tree, editor);
        }
    })
    .await;
}

struct Service {
    subscription: Subscription,
    shown: Option<Shown>,
    git: Git,
}

struct Shown {
    root: PathBuf,
    folders: HashSet<PathBuf>,
    trust_full: bool,
    root_is_missing: bool,
    /// What was read last, so that only differences are passed on.
    contents: Contents,
    changes: Changes,
    /// The folders with the files that tell about commits and what is staged.
    git_folders: HashSet<PathBuf>,
}

/// When to ask git for changes. That can take long in a large repository.
#[derive(Default)]
struct Git {
    running: Option<JoinHandle<(PathBuf, Changes)>>,
    is_wanted: bool,
    started: Option<Instant>,
    /// How long it took the last time.
    duration: Duration,
}

impl Git {
    /// Not before this, so that a stream of changes doesn't keep the computer busy.
    fn earliest(&self, factor: u32) -> Instant {
        let now = Instant::now();
        self.started
            .map_or(now, |started| started + self.duration * factor)
    }
}

impl Service {
    async fn run(mut self, mut events: UnboundedReceiver<FileTreeEvent>) {
        let mut interval = interval(INTERVAL);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let is_shown = self.shown.is_some();
            let next_git = self.git.earliest(2);
            let can_ask_git = self.git.is_wanted && self.git.running.is_none();
            let git_result = async {
                match &mut self.git.running {
                    Some(running) => running.await,
                    None => pending().await,
                }
            };
            tokio::select! {
                event = events.recv() => match event {
                    Some(event) => self.handle(event).await,
                    None => return,
                },
                result = git_result => {
                    self.git.running = None;
                    if let Some(started) = self.git.started {
                        self.git.duration = started.elapsed();
                    }
                    if let Ok((root, changes)) = result {
                        self.changes_found(&root, changes).await;
                    }
                }
                () = sleep_until(next_git), if can_ask_git && is_shown => {
                    self.ask_git();
                }
                _ = interval.tick(), if is_shown => {
                    self.read(|_| true).await;
                    if self.git.earliest(20) <= Instant::now() {
                        self.git.is_wanted = true;
                    }
                }
            }
        }
    }

    async fn handle(&mut self, event: FileTreeEvent) {
        match event {
            FileTreeEvent::Shown {
                root,
                folders,
                trust_full,
            } => self.show(root, folders, trust_full).await,
            FileTreeEvent::Closed => {
                self.shown = None;
                self.subscription.watch(Vec::new());
            }
            FileTreeEvent::Filtered {
                root,
                include_hidden,
            } => {
                // Not waited for, because the folders matter more.
                spawn_blocking(move || {
                    let index = read_all(&root, include_hidden);
                    job::dispatch_blocking(move |editor, compositor| {
                        if let Some(view) = compositor.find::<EditorView>() {
                            view.file_tree
                                .set_index(editor, &root, include_hidden, index);
                        }
                    });
                });
            }
            FileTreeEvent::Refresh => {
                self.git.is_wanted = true;
                self.read(|_| true).await;
            }
            FileTreeEvent::Changed(changes) => {
                self.git.is_wanted = true;
                self.read(|folder| affects(&changes, folder)).await;
            }
        }
    }

    async fn show(&mut self, root: PathBuf, folders: HashSet<PathBuf>, trust_full: bool) {
        match &mut self.shown {
            Some(shown) if shown.root == root && shown.trust_full == trust_full => {
                shown.contents.retain(|folder, _| folders.contains(folder));
                shown.folders = folders;
            }
            shown => {
                let folder = root.clone();
                let git_folders = spawn_blocking(move || git_folders(&folder, trust_full)).await;
                *shown = Some(Shown {
                    root,
                    folders,
                    trust_full,
                    root_is_missing: false,
                    contents: Contents::new(),
                    changes: Changes::new(),
                    git_folders: git_folders.unwrap_or_default(),
                });
                self.git.is_wanted = true;
            }
        }
        let Some(shown) = &self.shown else {
            return;
        };
        let known: HashSet<_> = shown.contents.keys().cloned().collect();
        let watched = shown.folders.iter().chain(&shown.git_folders);
        let watches = watched.map(|folder| Watch {
            folder: folder.clone(),
            recursive: false,
            root: Some(shown.root.clone()),
        });
        // First, so that nothing goes unnoticed between reading and watching.
        self.subscription.watch(watches.collect());
        self.read(|folder| !known.contains(folder)).await;
    }

    /// Reads the open folders that `filter` selects, and passes on what is new.
    async fn read(&mut self, filter: impl Fn(&Path) -> bool) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let folders = shown.folders.iter().filter(|folder| filter(folder));
        let mut folders: Vec<_> = folders.cloned().collect();
        if folders.is_empty() {
            return;
        }
        // Outer ones first, to draw them in that order.
        folders.sort();
        let results = spawn_blocking(move || {
            let read = |folder: PathBuf| {
                let entries = read_folder(&folder);
                (folder, entries)
            };
            folders.into_iter().map(read).collect::<Vec<_>>()
        });
        let Ok(results) = results.await else {
            return;
        };

        let mut news = Vec::new();
        let mut error = None;
        for (folder, entries) in results {
            match entries {
                Ok(entries) => {
                    if folder == shown.root {
                        shown.root_is_missing = false;
                    }
                    if shown.contents.get(&folder) != Some(&entries) {
                        shown.contents.insert(folder.clone(), entries.clone());
                        news.push((folder, Some(entries)));
                    }
                }
                Err(err) => {
                    shown.contents.remove(&folder);
                    if folder == shown.root {
                        // It stays open, so this happens again and again.
                        if std::mem::replace(&mut shown.root_is_missing, true) {
                            continue;
                        }
                    } else {
                        shown.folders.remove(&folder);
                    }
                    if err.kind() != io::ErrorKind::NotFound {
                        error = Some(format!("Can't read {}: {err}", folder.display()));
                    }
                    news.push((folder, None));
                }
            }
        }
        if !news.is_empty() {
            let root = shown.root.clone();
            update(move |tree, editor| tree.set_contents(editor, &root, news, error)).await;
        }
    }

    fn ask_git(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        let (root, trust_full) = (shown.root.clone(), shown.trust_full);
        self.git.is_wanted = false;
        self.git.started = Some(Instant::now());
        self.git.running = Some(spawn_blocking(move || {
            let changes = find_changes(DiffProviderRegistry::default(), &root, trust_full);
            (root, changes)
        }));
    }

    async fn changes_found(&mut self, root: &Path, changes: Changes) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        if shown.root != root {
            self.git.is_wanted = true;
        } else if shown.changes != changes {
            shown.changes = changes.clone();
            update(move |tree, _| tree.set_changes(changes)).await;
        }
    }
}

/// Whether what is in `folder` may be different after `changes`.
fn affects(changes: &FileChanges, folder: &Path) -> bool {
    changes.overflow
        || changes.paths.keys().any(|path| {
            path.parent() == Some(folder)
                || folder.starts_with(path)
                // Other files may be ignored now.
                || path.file_name().is_some_and(|name| name == ".gitignore")
        })
}

fn git_folders(root: &Path, trust_full: bool) -> HashSet<PathBuf> {
    // The file doesn't have to exist.
    let files = DiffProviderRegistry::default().get_head_files(&root.join("file"), trust_full);
    let folders = files.iter().filter_map(|file| file.parent());
    folders.map(Path::to_owned).collect()
}

#[cfg(test)]
mod test {
    use nelix_view::file_watcher::ChangeKind;

    use super::*;

    #[test]
    fn a_change_affects_the_folder_that_it_is_in() {
        let affected = |path: &str, folder: &str| {
            let changes = FileChanges {
                paths: [(PathBuf::from(path), ChangeKind::Changed)].into(),
                overflow: false,
            };
            affects(&changes, Path::new(folder))
        };
        assert!(affected("a/b", "a"));
        assert!(affected("a", "a"));
        assert!(affected("a", "a/b"));
        assert!(affected("a/.gitignore", "a/b/c"));
        assert!(!affected("a/b/c", "a"));
        assert!(!affected("b", "a"));
    }
}
