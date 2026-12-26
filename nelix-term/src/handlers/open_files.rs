//! Follows what other programs do to open files and to the repositories they are in.
//!
//! The file watcher tells of most changes at once. Because it can miss some, everything is also
//! checked when the terminal gains focus and now and then. All of that happens in the background,
//! and only the results are applied on the main thread.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use nelix_lsp::lsp::FileChangeType;
use nelix_stdx::{FileStamp, path::normalize};
use nelix_vcs::DiffProviderRegistry;
use nelix_view::{
    DocumentId, Editor,
    comparison::{NewText, Versions},
    document::{ChangedOnDisk, DiskChange, DiskStatus, Followed, VersionControl},
    editor::{Action, Severity},
    file_watcher::{FileChanges, FileWatcher, Subscription, Watch},
    handlers::open_files::{OpenFile, OpenFilesEvent},
};
use parking_lot::Mutex;
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, WeakUnboundedSender, unbounded_channel},
    task::spawn_blocking,
    time::{MissedTickBehavior, interval, sleep},
};

use super::completion::{edit_outside_completion, once_menu_closed};
use crate::{
    commands::comparing::{show_comparison, title},
    compositor::Compositor,
    job, ui,
};

/// How often to look for changes that the watcher missed.
const INTERVAL: Duration = Duration::from_secs(5);

/// How long a program may take to put a new file in place of the one it deleted.
const REPLACEMENT_TIME: Duration = Duration::from_millis(200);

const CONFLICT_ID: &str = "file-conflict-select";

pub(super) fn spawn(watcher: &FileWatcher) -> UnboundedSender<OpenFilesEvent> {
    let (events, receiver) = unbounded_channel();
    let weak = events.downgrade();
    let subscription = watcher.subscribe(move |changes| {
        if let Some(events) = weak.upgrade() {
            let _ = events.send(OpenFilesEvent::Changed(changes));
        }
    });
    let open_files = OpenFiles {
        events: events.downgrade(),
        files: HashMap::new(),
        subscription: Arc::new(subscription),
        places: Arc::default(),
        latest_places: Arc::default(),
        checking_heads: Arc::default(),
    };
    tokio::spawn(open_files.run(receiver));
    events
}

struct OpenFiles {
    events: WeakUnboundedSender<OpenFilesEvent>,
    files: HashMap<DocumentId, OpenFile>,
    subscription: Arc<Subscription>,
    places: Arc<Mutex<Places>>,
    /// Counts the searches for places, so that a slow one doesn't replace the result of a later
    /// one.
    latest_places: Arc<AtomicU64>,
    checking_heads: Arc<tokio::sync::Mutex<()>>,
}

/// Where to look for changes.
#[derive(Default)]
struct Places {
    /// The path of each document, and those it leads to if it is a symlink.
    paths: HashMap<DocumentId, Vec<PathBuf>>,
    heads: Vec<Head>,
}

/// What tells which commit is checked out in a repository.
#[derive(Clone)]
struct Head {
    files: Vec<PathBuf>,
    /// The open files in the repository, and the stamps that `files` had when their diff bases
    /// and branch names were read. `None` if these are outdated.
    open: Vec<(OpenFile, Option<Stamps>)>,
}

type Stamps = Vec<Option<FileStamp>>;

fn stamps(files: &[PathBuf]) -> Stamps {
    files.iter().map(|path| FileStamp::of(path)).collect()
}

impl OpenFiles {
    async fn run(mut self, mut events: UnboundedReceiver<OpenFilesEvent>) {
        let mut interval = interval(INTERVAL);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let first = tokio::select! {
                event = events.recv() => match event {
                    Some(event) => event,
                    None => return,
                },
                _ = interval.tick() => {
                    self.check_all();
                    continue;
                }
            };
            // Many files can be opened at once.
            let mut moved = self.handle(first);
            while let Ok(event) = events.try_recv() {
                moved |= self.handle(event);
            }
            if moved {
                self.find_places();
            }
        }
    }

    /// Returns whether the places to look for changes may be different now.
    fn handle(&mut self, event: OpenFilesEvent) -> bool {
        match event {
            OpenFilesEvent::Opened(file) => {
                self.files.insert(file.doc, file);
                true
            }
            OpenFilesEvent::Closed(doc) => self.files.remove(&doc).is_some(),
            OpenFilesEvent::Missed => true,
            OpenFilesEvent::Found => {
                self.check_heads(false);
                false
            }
            OpenFilesEvent::FocusGained => {
                self.check_all();
                false
            }
            OpenFilesEvent::Refused { doc, ask } => {
                if let Some(file) = self.files.get(&doc) {
                    check(file.clone(), ask);
                }
                false
            }
            OpenFilesEvent::Changed(changes) => self.check_changed(&changes),
        }
    }

    fn check_changed(&self, changes: &FileChanges) -> bool {
        let mut moved = false;
        let places = self.places.lock();
        for (doc, paths) in &places.paths {
            if paths.iter().any(|path| changes.affect(path))
                && let Some(file) = self.files.get(doc)
            {
                check(file.clone(), false);
                moved |= paths.len() > 1;
            }
        }
        let mut head_files = places.heads.iter().flat_map(|head| &head.files);
        if head_files.any(|path| changes.affect(path)) {
            self.check_heads(false);
        }
        moved
    }

    /// Looks for changes that the watcher missed.
    fn check_all(&self) {
        for file in self.files.values().cloned() {
            let events = self.events.clone();
            tokio::spawn(async move {
                let look = file.clone();
                let found = spawn_blocking(move || look.disk.check(&look.path, true)).await;
                // Checked again, because that allows for files that are being replaced.
                if let Ok(Some(_)) = found {
                    check(file, false);
                    if let Some(events) = events.upgrade() {
                        let _ = events.send(OpenFilesEvent::Missed);
                    }
                }
            });
        }
        self.check_heads(true);
    }

    fn check_heads(&self, if_idle: bool) {
        let checking = self.checking_heads.clone();
        let places = self.places.clone();
        let events = self.events.clone();
        spawn_blocking(move || {
            let _checking = match checking.clone().try_lock_owned() {
                Ok(guard) => guard,
                Err(_) if if_idle => return,
                Err(_) => checking.blocking_lock_owned(),
            };
            // Before reading the commits, so that another change meanwhile is found later. Not while
            // the places are locked, because this can be slow.
            let heads: Vec<_> = places
                .lock()
                .heads
                .iter()
                .map(|it| it.files.clone())
                .collect();
            let stamps: HashMap<_, _> = heads
                .into_iter()
                .map(|files| {
                    let stamps = stamps(&files);
                    (files, stamps)
                })
                .collect();
            let mut outdated = Vec::new();
            for head in &mut places.lock().heads {
                let Some(stamps) = stamps.get(&head.files) else {
                    continue;
                };
                for (file, seen) in &mut head.open {
                    if seen.as_ref() != Some(stamps) {
                        *seen = Some(stamps.clone());
                        outdated.push(file.clone());
                    }
                }
            }
            if outdated.is_empty() {
                return;
            }
            outdated.into_iter().for_each(refresh_version_control);
            // Another branch has its commit in another file.
            if let Some(events) = events.upgrade() {
                let _ = events.send(OpenFilesEvent::Missed);
            }
        });
    }

    /// Finds out where to look for changes, and watches these places.
    fn find_places(&self) {
        let number = self.latest_places.fetch_add(1, Ordering::Relaxed) + 1;
        let latest = self.latest_places.clone();
        let files: Vec<_> = self.files.values().cloned().collect();
        let places = self.places.clone();
        let subscription = self.subscription.clone();
        let events = self.events.clone();
        spawn_blocking(move || {
            let (mut found, watches) = Places::find(files);
            let mut places = places.lock();
            if latest.load(Ordering::Relaxed) == number {
                found.keep_stamps(&places);
                *places = found;
                subscription.watch(watches);
                drop(places);
                // Some may be outdated already.
                if let Some(events) = events.upgrade() {
                    let _ = events.send(OpenFilesEvent::Found);
                }
            }
        });
    }
}

impl Places {
    fn find(open: Vec<OpenFile>) -> (Self, Vec<Watch>) {
        let providers = DiffProviderRegistry::default();
        let mut places = Self::default();
        let mut folders: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut heads: HashMap<PathBuf, Head> = HashMap::new();
        for file in open {
            let paths = with_link_targets(&file.path);
            let head_files = providers.get_head_files(&file.path, file.trust_full);
            for path in paths.iter().chain(&head_files) {
                if let Some(folder) = path.parent() {
                    folders.insert(folder.to_owned(), file.root.clone());
                }
            }
            places.paths.insert(file.doc, paths);
            if let Some(first) = head_files.first() {
                let head = heads.entry(first.clone()).or_insert_with(|| Head {
                    files: head_files,
                    open: Vec::new(),
                });
                head.open.push((file, None));
            }
        }
        for head in heads.values_mut() {
            let stamps = stamps(&head.files);
            for (file, seen) in &mut head.open {
                // It can have changed between opening the file and now.
                let opened = file.disk.created();
                if !stamps.iter().flatten().any(|it| it.is_since(opened)) {
                    *seen = Some(stamps.clone());
                }
            }
        }
        places.heads = heads.into_values().collect();
        let watches = folders
            .into_iter()
            .filter(|(folder, root)| can_watch(folder, root))
            .map(|(folder, root)| Watch {
                folder,
                recursive: false,
                root: Some(root),
            });
        (places, watches.collect())
    }

    /// Changes since the last check still have to be noticed.
    fn keep_stamps(&mut self, old: &Self) {
        let old: HashMap<_, _> = old
            .heads
            .iter()
            .flat_map(|head| head.open.iter().map(move |open| (&head.files, open)))
            .map(|(files, (file, seen))| ((file.doc, &file.path), (files, seen)))
            .collect();
        for head in &mut self.heads {
            for (file, seen) in &mut head.open {
                if let Some((files, old)) = old.get(&(file.doc, &file.path)) {
                    // Another branch is checked out if the files are others.
                    *seen = Option::clone(old).filter(|_| **files == head.files);
                }
            }
        }
    }
}

/// Windows refuses to rename a folder while one inside it is watched. In a workspace only its root
/// is watched, but elsewhere that would get in the way, so there the regular check has to do.
fn can_watch(folder: &Path, root: &Path) -> bool {
    let in_workspace = || {
        let (_, is_fallback) = nelix_loader::find_workspace_in(root);
        !is_fallback && folder.starts_with(root)
    };
    !cfg!(windows) || in_workspace()
}

/// `path`, and if it is a symlink the paths that it leads to.
fn with_link_targets(path: &Path) -> Vec<PathBuf> {
    let mut paths = vec![path.to_owned()];
    let mut seen = HashSet::from([path.to_owned()]);
    while let Some(last) = paths.last()
        && let Ok(target) = std::fs::read_link(last)
        && let Some(folder) = last.parent()
        && let target = normalize(folder.join(target))
        && seen.insert(target.clone())
    {
        paths.push(target);
    }
    paths
}

fn refresh_version_control(file: OpenFile) {
    let providers = DiffProviderRegistry::default();
    let version_control = VersionControl::read(&providers, &file.path, file.trust_full);
    job::dispatch_blocking(move |editor, _| {
        if let Some(doc) = editor.document_mut(file.doc)
            && doc.path() == Some(&file.path)
        {
            doc.set_version_control(version_control);
        }
    });
}

/// Looks for changes to a file and makes its document follow them. With `ask`, the user chooses
/// what to keep if there is a conflict, even if it is an old one.
fn check(file: OpenFile, ask: bool) {
    tokio::spawn(async move {
        let look = || {
            let file = file.clone();
            spawn_blocking(move || file.disk.check(&file.path, false))
        };
        let mut change = look().await.ok().flatten();
        if change.as_ref().is_some_and(DiskChange::is_deletion) {
            sleep(REPLACEMENT_TIME).await;
            change = look().await.ok().flatten();
        }
        if change.is_some() || ask {
            job::dispatch(move |editor, compositor| {
                once_menu_closed(editor, compositor, move |editor, compositor| {
                    follow(editor, compositor, file, change, ask);
                });
            })
            .await;
        }
    });
}

fn follow(
    editor: &mut Editor,
    compositor: &mut Compositor,
    file: OpenFile,
    change: Option<DiskChange>,
    ask: bool,
) {
    let mut followed = Followed::Nothing;
    if let Some(change) = change {
        edit_outside_completion(editor, compositor, |editor| {
            followed = editor.follow_disk(file.doc, change);
        });
    }
    let Some(doc) = editor.document(file.doc) else {
        return;
    };
    let name = doc.display_name().into_owned();
    let conflict = doc.disk_status() == DiskStatus::Conflict;
    let visible = editor.tree.views().any(|(view, _)| view.doc == file.doc);

    if followed == Followed::Outdated {
        check(file, ask);
        return;
    }
    // An error is about something that the user just did, so it matters more.
    let status = editor.get_status();
    if !status.is_some_and(|(_, severity)| *severity == Severity::Error) {
        match followed {
            Followed::Reloaded if visible => {
                editor.set_status(format!("'{name}' was changed by another program"));
            }
            Followed::Conflict => editor.set_warning(format!(
                "'{name}' was changed by another program too, :w lets you choose what to keep"
            )),
            Followed::Deleted => editor.set_warning(format!(
                "'{name}' was deleted by another program, :w creates it again"
            )),
            Followed::Reloaded | Followed::Nothing | Followed::Outdated => (),
        }
    }
    if followed != Followed::Nothing {
        // The watcher may have missed it. If not, this is left out.
        let kind = match followed {
            Followed::Deleted => FileChangeType::DELETED,
            _ => FileChangeType::CHANGED,
        };
        let handler = editor.language_servers.file_event_handler.downgrade();
        handler.files_changed_outside(vec![(file.path, kind)]);
    }
    if ask && conflict && view!(editor).doc == file.doc {
        compositor.replace_or_push(CONFLICT_ID, conflict_select(file.doc, &name));
    }
}

/// A document couldn't be saved because another program changed its file.
pub fn save_was_refused(editor: &mut Editor, refused: &ChangedOnDisk) {
    if !refused.automatic {
        editor.set_error(refused.to_string());
    }
    let _ = editor.handlers.open_files.send(OpenFilesEvent::Refused {
        doc: refused.doc_id,
        ask: !refused.automatic,
    });
}

#[derive(Debug, Clone, Copy)]
enum ConflictChoice {
    /// First, because a stray Enter does no harm here.
    Compare,
    KeepMine,
    Reload,
}

impl ui::menu::Item for ConflictChoice {
    type Data = ();

    fn format(&self, _data: &Self::Data) -> tui::widgets::Row<'_> {
        match self {
            Self::Compare => "Compare",
            Self::KeepMine => "Keep mine and overwrite the file",
            Self::Reload => "Reload from disk and discard mine",
        }
        .into()
    }
}

fn conflict_select(doc_id: DocumentId, name: &str) -> ui::Select<ConflictChoice> {
    let message = format!("'{name}' was changed by another program and has unsaved changes.");
    let choices = [
        ConflictChoice::Compare,
        ConflictChoice::KeepMine,
        ConflictChoice::Reload,
    ];
    ui::Select::new(message, choices, (), move |editor, choice, event| {
        if event != ui::PromptEvent::Validate {
            return;
        }
        match choice {
            ConflictChoice::Compare => compare(editor, doc_id),
            ConflictChoice::KeepMine => {
                let Some(doc) = editor.document_mut(doc_id) else {
                    return;
                };
                doc.keep_over_conflict();
                // Refused again if the file changed since.
                if let Err(err) = editor.save::<PathBuf>(doc_id, None, false) {
                    editor.set_error(format!("Error saving: {err}"));
                }
            }
            ConflictChoice::Reload => editor.reload_conflict(doc_id),
        }
    })
}

/// Shows what differs between a file and its document.
fn compare(editor: &mut Editor, doc_id: DocumentId) {
    let Some(doc) = editor.document(doc_id) else {
        return;
    };
    let Some(contents) = doc.conflict() else {
        return;
    };
    let versions = Versions {
        old: contents.text.clone(),
        old_title: title(doc.path().unwrap_or(Path::new("")), "on disk"),
        new: NewText::Document,
    };
    if view!(editor).doc != doc_id {
        editor.switch(doc_id, Action::Replace);
    }
    show_comparison(editor, versions);
    let yours = match editor.comparison {
        Some(_) => "Your text is on the right",
        None => "Lines with + are yours",
    };
    editor.set_status(format!(
        "{yours}. :w in the file lets you choose what to keep"
    ));
}

#[cfg(test)]
mod test {
    #[cfg(unix)]
    #[test]
    fn follows_links_until_they_repeat() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::create_dir(path("folder")).unwrap();
        std::fs::write(path("file"), "").unwrap();
        symlink("../file", path("folder/second")).unwrap();
        symlink("folder/second", path("first")).unwrap();
        assert_eq!(
            super::with_link_targets(&path("first")),
            [path("first"), path("folder/second"), path("file")]
        );

        symlink("loop", path("loop")).unwrap();
        assert_eq!(super::with_link_targets(&path("loop")), [path("loop")]);
    }
}
