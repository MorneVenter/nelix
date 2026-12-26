//! Tells the rest of the editor which files other programs change.
//!
//! Subscribers say which folders they are interested in, see [`FileWatcher::subscribe`]. A thread
//! watches these, collects the changes until things calm down, and hands each subscriber those in
//! its folders.
//!
//! Notifications aren't reliable: network drives and some containers send none, and the system
//! limits how much can be watched. What must not be missed also has to be checked now and then.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, iter,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use ignore::WalkBuilder;
use notify::{
    Config, ErrorKind, EventKind, EventKindMask, PathOp, RecommendedWatcher, RecursiveMode,
    Watcher,
    event::{ModifyKind, RenameMode},
};

/// Changes are reported once there were none for this long.
const QUIET: Duration = Duration::from_millis(100);
/// Changes are reported after this long, even if there are more.
const PATIENCE: Duration = Duration::from_secs(1);

/// The most folders to watch below one folder on systems that need a watch for each. Beyond that,
/// starting takes long and the system's limit is near.
const MAX_FOLDERS: usize = 20_000;

/// Whether the system can watch everything below a folder at once. If so, that is better than
/// watching many folders: macOS limits their number, and on Windows a folder can't be renamed
/// while one inside it is watched.
const WATCHES_TREES: bool = cfg!(any(target_os = "macos", windows));

/// Whether events also say what happened to a file earlier. On macOS, one that is deleted can be
/// reported as created and deleted, even if it was created in an earlier batch.
const REPEATS_HISTORY: bool = cfg!(target_os = "macos");

/// A folder to watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    /// It doesn't have to exist yet.
    pub folder: PathBuf,
    /// Whether to watch everything below the folder too, except what git ignores.
    pub recursive: bool,
    /// A folder around this one that is likely to contain other watched folders, such as the
    /// workspace.
    pub root: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Created,
    Changed,
    Deleted,
}

/// The files that changed, by the paths that the subscriber uses for them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileChanges {
    /// If a folder is among these, anything inside it may have changed.
    pub paths: BTreeMap<PathBuf, ChangeKind>,
    /// Too much changed at once, so any file may have changed.
    pub overflow: bool,
}

impl FileChanges {
    /// Whether the file at `path` may have changed.
    pub fn affect(&self, path: &Path) -> bool {
        self.overflow || path.ancestors().any(|path| self.paths.contains_key(path))
    }

    fn is_empty(&self) -> bool {
        self.paths.is_empty() && !self.overflow
    }
}

type Callback = Box<dyn Fn(FileChanges) + Send>;

enum Message {
    Subscribe(u64, Callback),
    Watch(u64, Vec<Watch>),
    Unsubscribe(u64),
    Event(notify::Result<notify::Event>),
    Stop,
}

/// See the [module documentation](self).
#[derive(Debug, Clone)]
pub struct FileWatcher(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    messages: Sender<Message>,
    next_id: AtomicU64,
}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::Stop);
    }
}

impl FileWatcher {
    pub fn spawn() -> Self {
        let (messages, receiver) = channel();
        let sender = messages.clone();
        let thread = thread::Builder::new().name("file watcher".to_owned());
        if let Err(err) = thread.spawn(move || Service::new(sender).run(&receiver)) {
            log::error!("changes to files won't be noticed at once: {err}");
        }
        Self(Arc::new(Shared {
            messages,
            next_id: AtomicU64::new(0),
        }))
    }

    /// Calls `callback` with each batch of changes in the folders passed to
    /// [`Subscription::watch`]. It runs on the watcher's thread, so it must not take long.
    pub fn subscribe(&self, callback: impl Fn(FileChanges) + Send + 'static) -> Subscription {
        let id = self.0.next_id.fetch_add(1, Ordering::Relaxed);
        let messages = self.0.messages.clone();
        let _ = messages.send(Message::Subscribe(id, Box::new(callback)));
        Subscription { id, messages }
    }
}

/// Ends when it is dropped.
#[derive(Debug)]
pub struct Subscription {
    id: u64,
    messages: Sender<Message>,
}

impl Subscription {
    /// Watches these folders instead of the previous ones. Each folder is reported as changed once
    /// it is watched for the first time, because it may have changed until then.
    pub fn watch(&self, watches: Vec<Watch>) {
        let _ = self.messages.send(Message::Watch(self.id, watches));
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::Unsubscribe(self.id));
    }
}

struct Subscriber {
    callback: Callback,
    watches: Vec<Located>,
}

/// A watch and where its folder really is, since the system reports changes there.
#[derive(Debug, Clone)]
struct Located {
    watch: Watch,
    real: PathBuf,
    /// The folder itself, or while it doesn't exist the closest one around it that does.
    existing: PathBuf,
    /// Where [`Watch::root`] really is.
    root: Option<PathBuf>,
}

impl Located {
    fn new(watch: Watch) -> Option<Self> {
        let (existing, real) = watch.folder.ancestors().find_map(|folder| {
            let real = fs::canonicalize(folder).ok().filter(|real| real.is_dir())?;
            Some((folder, real))
        })?;
        let missing = watch.folder.strip_prefix(existing).ok()?;
        let root = watch.root.as_ref().and_then(|it| fs::canonicalize(it).ok());
        Some(Self {
            // Joining an empty path would add a separator.
            real: if missing.as_os_str().is_empty() {
                real.clone()
            } else {
                real.join(missing)
            },
            existing: real,
            root,
            watch,
        })
    }

    /// The subscriber's name for `path`, if a change there matters to it.
    fn name_of(&self, path: &Path) -> Option<PathBuf> {
        if self.real.starts_with(path) {
            return Some(self.watch.folder.clone());
        }
        let inside = path.strip_prefix(&self.real).ok()?;
        (self.watch.recursive || inside.components().count() == 1)
            .then(|| self.watch.folder.join(inside))
    }
}

/// What one batch of events did to each path.
#[derive(Default)]
struct Pending {
    /// Whether the path was created or deleted first, or neither.
    first: HashMap<PathBuf, ChangeKind>,
    /// What was created, deleted or moved at any time, and may not be what it was.
    replaced: HashSet<PathBuf>,
    overflow: bool,
    since: Option<Instant>,
}

impl Pending {
    fn add(&mut self, path: PathBuf, kind: ChangeKind) {
        self.since.get_or_insert_with(Instant::now);
        if kind != ChangeKind::Changed {
            self.replaced.insert(path.clone());
        }
        self.first.entry(path).or_insert(kind);
    }

    /// The changes from the start to the end of the batch.
    fn take(&mut self, exists: impl Fn(&Path) -> bool) -> FileChanges {
        let Self {
            first, overflow, ..
        } = std::mem::take(self);
        let paths = first.into_iter().filter_map(|(path, first)| {
            let kind = match (first, exists(&path)) {
                // Such as a temporary file.
                (ChangeKind::Created, false) if !REPEATS_HISTORY => return None,
                (ChangeKind::Created, true) => ChangeKind::Created,
                (_, false) => ChangeKind::Deleted,
                // Many programs save by replacing the file.
                (_, true) => ChangeKind::Changed,
            };
            Some((path, kind))
        });
        FileChanges {
            paths: paths.collect(),
            overflow,
        }
    }
}

struct Service {
    messages: Sender<Message>,
    /// `None` until something has to be watched, or if that isn't possible.
    watcher: Option<RecommendedWatcher>,
    failed: bool,
    subscribers: BTreeMap<u64, Subscriber>,
    /// The folders that the system watches.
    watched: HashMap<PathBuf, (RecursiveMode, FolderId)>,
    pending: Pending,
}

/// Identifies a folder, to notice that another one took its place.
type FolderId = Option<(u64, u64)>;

fn folder_id(folder: &Path) -> FolderId {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = folder.metadata().ok()?;
        Some((metadata.dev(), metadata.ino()))
    }
    #[cfg(windows)]
    {
        use winapi_util::{Handle, file};
        let information = file::information(Handle::from_path_any(folder).ok()?).ok()?;
        // The time alone can be the same if a folder is replaced quickly, and some file systems
        // have no useful index.
        Some((information.file_index(), information.creation_time()?))
    }
}

impl Service {
    fn new(messages: Sender<Message>) -> Self {
        Self {
            messages,
            watcher: None,
            failed: false,
            subscribers: BTreeMap::new(),
            watched: HashMap::new(),
            pending: Pending::default(),
        }
    }

    fn run(mut self, messages: &Receiver<Message>) {
        loop {
            let message = match self.pending.since {
                Some(since) => {
                    let left = PATIENCE.saturating_sub(since.elapsed());
                    match messages.recv_timeout(QUIET.min(left)) {
                        Err(RecvTimeoutError::Timeout) => {
                            self.report();
                            continue;
                        }
                        message => message.ok(),
                    }
                }
                None => messages.recv().ok(),
            };
            match message {
                Some(Message::Subscribe(id, callback)) => {
                    let watches = Vec::new();
                    self.subscribers
                        .insert(id, Subscriber { callback, watches });
                }
                Some(Message::Watch(id, watches)) => {
                    if let Some(subscriber) = self.subscribers.get_mut(&id) {
                        let located = watches.into_iter().filter_map(Located::new).collect();
                        let old = std::mem::replace(&mut subscriber.watches, located);
                        for new in &subscriber.watches {
                            if !old.iter().any(|old| old.watch == new.watch) {
                                self.pending.add(new.real.clone(), ChangeKind::Changed);
                            }
                        }
                        self.update_watches();
                        self.relocate(&[]);
                    }
                }
                Some(Message::Unsubscribe(id)) => {
                    self.subscribers.remove(&id);
                    self.update_watches();
                }
                Some(Message::Event(event)) => self.collect(event),
                Some(Message::Stop) | None => return,
            }
        }
    }

    fn collect(&mut self, event: notify::Result<notify::Event>) {
        let event = match event {
            Ok(event) => event,
            Err(err) => {
                log::warn!("changes to files may go unnoticed: {err}");
                // On Windows, a watch can end like this when its folder is replaced. Other
                // reasons would only make a new watch fail too.
                for path in err.paths {
                    let watched = self.watched.get(&path);
                    if watched.is_some_and(|(_, id)| *id != folder_id(&path)) {
                        self.pending.add(path, ChangeKind::Deleted);
                    }
                }
                return;
            }
        };
        if event.need_rescan() {
            self.pending.since.get_or_insert_with(Instant::now);
            self.pending.overflow = true;
        }
        let kinds: &[ChangeKind] = match event.kind {
            EventKind::Access(_) | EventKind::Other => return,
            EventKind::Create(_) => &[ChangeKind::Created],
            EventKind::Remove(_) => &[ChangeKind::Deleted],
            EventKind::Modify(ModifyKind::Name(RenameMode::From)) => &[ChangeKind::Deleted],
            EventKind::Modify(ModifyKind::Name(RenameMode::To)) => &[ChangeKind::Created],
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
                &[ChangeKind::Deleted, ChangeKind::Created]
            }
            // A rename on macOS, for each of both paths.
            EventKind::Modify(ModifyKind::Name(_)) => {
                for path in event.paths {
                    let kind = if path.exists() {
                        ChangeKind::Created
                    } else {
                        ChangeKind::Deleted
                    };
                    self.add_if_watched(path, kind);
                }
                return;
            }
            EventKind::Any | EventKind::Modify(_) => &[ChangeKind::Changed],
        };
        let last = *kinds.last().expect("none of these is empty");
        let kinds = kinds.iter().copied().chain(iter::repeat(last));
        for (path, kind) in event.paths.into_iter().zip(kinds) {
            self.add_if_watched(path, kind);
        }
    }

    /// Watching a whole tree also brings events that nobody asked for, and there can be many.
    fn add_if_watched(&mut self, path: PathBuf, kind: ChangeKind) {
        let mut watches = self.subscribers.values().flat_map(|it| &it.watches);
        if watches.any(|watch| watch.name_of(&path).is_some()) {
            self.pending.add(path, kind);
        }
    }

    fn report(&mut self) {
        // A deleted or moved folder isn't watched anymore, even if there is a new one in its place.
        let replaced: Vec<_> = self.pending.replaced.iter().cloned().collect();
        let watched = self.watched.keys();
        let ended: Vec<_> = watched
            .filter(|folder| replaced.iter().any(|path| folder.starts_with(path)))
            .cloned()
            .collect();
        for folder in &ended {
            self.stop(folder);
        }

        for folder in replaced.iter().filter(|path| is_folder(path)) {
            self.add_contents(folder);
        }

        let mut relocate = self.pending.overflow || !ended.is_empty();
        let changes = self.pending.take(|path| path.symlink_metadata().is_ok());
        for subscriber in self.subscribers.values() {
            let mut named = FileChanges {
                overflow: changes.overflow,
                ..Default::default()
            };
            for watch in &subscriber.watches {
                for (path, kind) in &changes.paths {
                    if let Some(name) = watch.name_of(path) {
                        named.paths.insert(name, *kind);
                    }
                }
                relocate |= replaced.iter().any(|path| watch.real.starts_with(path));
            }
            if !named.is_empty() {
                (subscriber.callback)(named);
            }
        }
        if relocate {
            self.relocate(&ended);
            self.update_watches();
        }
    }

    /// Follows folders that appeared, disappeared or lead elsewhere now. Those in `ended` were
    /// replaced, so there may be a new folder with other contents.
    fn relocate(&mut self, mut ended: &[PathBuf]) {
        // It can happen again before the new places are watched, but hardly forever.
        for _ in 0..10 {
            let mut moved = false;
            for subscriber in self.subscribers.values_mut() {
                for located in &mut subscriber.watches {
                    let Some(new) = Located::new(located.watch.clone()) else {
                        continue;
                    };
                    let same = (&new.real, &new.existing) == (&located.real, &located.existing);
                    if !same || ended.contains(&new.existing) {
                        self.pending.add(new.real.clone(), ChangeKind::Changed);
                        *located = new;
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
            ended = &[];
            self.update_watches();
        }
    }

    /// A folder can appear with contents, which the system says nothing about.
    fn add_contents(&mut self, folder: &Path) {
        let mut watches = self.subscribers.values().flat_map(|it| &it.watches);
        if !watches.any(|it| it.watch.recursive && folder.starts_with(&it.real)) {
            return;
        }
        let Some(parent) = folder.parent() else {
            return;
        };
        // From the parent, since a walk doesn't ask whether the folder it starts at is ignored.
        let contents = || {
            let wanted = folder.to_owned();
            let entries = walk(parent, move |path| {
                path.starts_with(&wanted) || wanted.starts_with(path)
            });
            let entries = entries.take(MAX_FOLDERS);
            entries.filter(|(path, _)| path.starts_with(folder))
        };
        // Watch first, so that nothing can appear unnoticed after it was listed.
        while !WATCHES_TREES {
            let folders = contents()
                .filter(|(path, is_folder)| *is_folder && !self.watched.contains_key(path));
            let folders: Vec<_> = folders
                .map(|(path, _)| (path, RecursiveMode::NonRecursive))
                .collect();
            if folders.is_empty() || !self.start(folders) {
                break;
            }
        }
        for (path, _) in contents() {
            self.pending.add(path, ChangeKind::Created);
        }
    }

    /// Makes the system watch what the subscribers want.
    fn update_watches(&mut self) {
        let watches = self.subscribers.values().flat_map(|it| &it.watches);
        let wanted = folders_to_watch(watches, WATCHES_TREES);

        let modes: HashMap<_, _> = wanted.iter().cloned().collect();
        let watched = self.watched.keys();
        let unwanted: Vec<_> = watched
            .filter(|folder| !modes.contains_key(*folder))
            .cloned()
            .collect();
        for folder in unwanted {
            self.stop(&folder);
        }
        self.start(wanted);
    }

    fn stop(&mut self, folder: &Path) {
        self.watched.remove(folder);
        if let Some(watcher) = &mut self.watcher {
            // This fails if the watch has already ended, because the folder is gone.
            let _ = watcher.unwatch(folder);
        }
    }

    /// Returns whether all of them are watched now.
    fn start(&mut self, folders: Vec<(PathBuf, RecursiveMode)>) -> bool {
        let mut new = Vec::new();
        for (folder, mode) in folders {
            // A watch ends or goes astray when its folder is deleted or moved.
            let id = folder_id(&folder);
            match self.watched.get(&folder) {
                Some(watched) if *watched == (mode, id) => continue,
                Some(_) => {
                    self.stop(&folder);
                    // Something may have happened in the new folder already.
                    self.pending.add(folder.clone(), ChangeKind::Changed);
                }
                None => (),
            }
            self.watched.insert(folder.clone(), (mode, id));
            new.push(match mode {
                RecursiveMode::Recursive => PathOp::watch_recursive(folder),
                RecursiveMode::NonRecursive => PathOp::watch_non_recursive(folder),
            });
        }
        if new.is_empty() || self.failed {
            return !self.failed;
        }

        let watcher = match &mut self.watcher {
            Some(watcher) => watcher,
            None => {
                let messages = self.messages.clone();
                let handler = move |event| {
                    let _ = messages.send(Message::Event(event));
                };
                // Without this mask, reading a file would count as an event too.
                let config = Config::default().with_event_kinds(EventKindMask::CORE);
                match RecommendedWatcher::new(handler, config) {
                    Ok(watcher) => self.watcher.insert(watcher),
                    Err(err) => {
                        log::warn!("changes to files won't be noticed at once: {err}");
                        self.failed = true;
                        return false;
                    }
                }
            }
        };
        let mut complete = true;
        while let Err(err) = watcher.update_paths(new) {
            complete = false;
            log::warn!("a folder can't be watched: {}", err.source);
            if let Some(op) = &err.origin {
                let folder = op.as_path();
                self.watched.remove(folder);
                // It was deleted just now, so the next report has to look for what is there.
                if matches!(err.source.kind, ErrorKind::PathNotFound) || !folder.exists() {
                    self.pending.add(folder.to_owned(), ChangeKind::Deleted);
                }
            }
            new = err.remaining;
            if matches!(err.source.kind, ErrorKind::MaxFilesWatch) {
                for op in &new {
                    self.watched.remove(op.as_path());
                }
                break;
            }
        }
        complete
    }
}

fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|it| it.is_dir())
}

/// The folders that the system has to watch, the most important ones first.
fn folders_to_watch<'a>(
    watches: impl Iterator<Item = &'a Located>,
    trees: bool,
) -> Vec<(PathBuf, RecursiveMode)> {
    let mut folders = Vec::new();
    let mut roots = Vec::new();
    for located in watches {
        let recursive = located.watch.recursive && located.real == located.existing;
        if recursive {
            roots.push(located.existing.clone());
        }
        let root = located
            .root
            .as_ref()
            .filter(|root| located.existing.starts_with(root) && located.existing != **root);
        match root {
            Some(root) if trees => roots.push(root.clone()),
            _ => folders.push(located.existing.clone()),
        }
    }
    if !trees {
        for root in roots {
            let inside = walk(&root, |_| true).filter(|(_, is_folder)| *is_folder);
            let count = folders.len();
            folders.extend(inside.take(MAX_FOLDERS).map(|(path, _)| path));
            if folders.len() - count == MAX_FOLDERS {
                log::warn!("{} has too many folders to watch", root.display());
            }
        }
        let mut seen = HashSet::new();
        folders.retain(|folder| seen.insert(folder.clone()));
        let folders = folders.into_iter();
        return folders
            .map(|folder| (folder, RecursiveMode::NonRecursive))
            .collect();
    }

    // Leave out folders that are watched with one around them.
    roots.sort();
    roots.dedup_by(|inner, outer| inner.starts_with(outer));
    folders.sort();
    folders.dedup();
    folders.retain(|folder| !roots.iter().any(|root| folder.starts_with(root)));
    let roots = roots.into_iter().map(|it| (it, RecursiveMode::Recursive));
    let folders = folders
        .into_iter()
        .map(|it| (it, RecursiveMode::NonRecursive));
    roots.chain(folders).collect()
}

/// What is in a folder and whether each is a folder itself, without what git ignores.
fn walk(
    folder: &Path,
    filter: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> impl Iterator<Item = (PathBuf, bool)> {
    WalkBuilder::new(folder)
        .hidden(false)
        .filter_entry(move |entry| entry.file_name() != ".git" && filter(entry.path()))
        .build()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let is_folder = entry.file_type()?.is_dir();
            Some((entry.into_path(), is_folder))
        })
}

#[cfg(test)]
mod test {
    use super::*;

    fn watch(folder: &Path) -> Watch {
        Watch {
            folder: folder.to_owned(),
            recursive: false,
            root: None,
        }
    }

    fn tree(folder: &Path) -> Watch {
        Watch {
            recursive: true,
            ..watch(folder)
        }
    }

    /// Collects changes until `condition` holds for all of them together.
    fn wait_until(
        receiver: &Receiver<FileChanges>,
        condition: impl Fn(&BTreeMap<PathBuf, ChangeKind>) -> bool,
    ) {
        let mut all = BTreeMap::new();
        while !condition(&all) {
            match receiver.recv_timeout(Duration::from_secs(15)) {
                Ok(changes) => all.extend(changes.paths),
                Err(err) => panic!("{err}, only got {all:?}"),
            }
        }
    }

    /// Subscribes to `watches` and waits until they are in place.
    fn subscribe(watches: Vec<Watch>) -> (FileWatcher, Subscription, Receiver<FileChanges>) {
        let watcher = FileWatcher::spawn();
        let (sender, receiver) = channel();
        let subscription = watcher.subscribe(move |changes| {
            let _ = sender.send(changes);
        });
        let folders: Vec<_> = watches.iter().map(|it| it.folder.clone()).collect();
        subscription.watch(watches);
        wait_until(&receiver, |all| {
            folders.iter().all(|folder| all.contains_key(folder))
        });
        (watcher, subscription, receiver)
    }

    /// Writes `file` until it is reported by all of `names` at once. While a folder is not watched
    /// yet, or is watched again, only the folder is reported.
    fn write_until_reported(receiver: &Receiver<FileChanges>, file: &Path, names: &[&Path]) {
        let mut tries = 0;
        loop {
            // Emptying an empty file wouldn't count as a change everywhere.
            fs::write(file, format!("try {tries}")).unwrap();
            match receiver.recv_timeout(Duration::from_millis(500)) {
                Ok(changes) if names.iter().all(|it| changes.paths.contains_key(*it)) => break,
                result => assert!(tries < 20, "{result:?}"),
            }
            tries += 1;
        }
    }

    #[test]
    fn reports_changes_in_the_folder_only() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir_all(folder.join("deeper")).unwrap();
        let (_watcher, _subscription, receiver) = subscribe(vec![watch(&folder)]);

        fs::write(dir.path().join("outside"), "").unwrap();
        fs::write(folder.join("deeper/file"), "").unwrap();
        fs::write(folder.join("file"), "").unwrap();
        wait_until(&receiver, |all| {
            assert!(!all.contains_key(&dir.path().join("outside")));
            assert!(!all.contains_key(&folder.join("deeper/file")));
            all.contains_key(&folder.join("file"))
        });
    }

    #[test]
    fn notices_a_folder_that_is_created_later_or_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("some/folder");
        let file = folder.join("file");
        let (_watcher, _subscription, receiver) = subscribe(vec![watch(&folder)]);
        for _ in 0..3 {
            fs::create_dir_all(&folder).unwrap();
            wait_until(&receiver, |all| all.contains_key(&folder));
            // The new folder is watched right after it was reported.
            write_until_reported(&receiver, &file, &[&file]);
            fs::remove_dir_all(dir.path().join("some")).unwrap();
            wait_until(&receiver, |all| {
                all.get(&folder) == Some(&ChangeKind::Deleted)
                    || all.get(&file) == Some(&ChangeKind::Deleted)
            });
        }
    }

    /// A service that watches `folder`, without its thread.
    fn service(folder: &Path) -> Service {
        let mut service = Service::new(channel().0);
        let watches = vec![Located::new(watch(folder)).unwrap()];
        let callback = Box::new(|_| ());
        let subscriber = Subscriber { callback, watches };
        service.subscribers.insert(0, subscriber);
        service
    }

    #[test]
    fn looks_again_if_a_folder_is_gone_before_it_is_watched() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let mut service = service(&folder);
        fs::remove_dir(&folder).unwrap();
        service.update_watches();
        service.report();
        let real = fs::canonicalize(dir.path()).unwrap();
        assert!(service.watched.contains_key(&real));
    }

    #[test]
    fn looks_again_if_a_watch_of_a_replaced_folder_fails() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let mut service = service(&folder);
        service.update_watches();
        let real = fs::canonicalize(&folder).unwrap();
        let error = || Err(notify::Error::generic("the watch ended").add_path(real.clone()));

        // It would fail again and again if the reason is another one.
        service.collect(error());
        assert_eq!(service.pending.replaced.len(), 0);

        fs::rename(&folder, dir.path().join("old")).unwrap();
        fs::create_dir(&folder).unwrap();
        let new = folder_id(&real);
        service.collect(error());
        service.report();
        assert_eq!(service.watched.get(&real).map(|it| it.1), Some(new));
        assert!(service.pending.first.contains_key(&real));
    }

    #[test]
    fn looks_again_if_a_folder_is_deleted_right_after_it_changed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let mut service = service(&folder);
        service.update_watches();
        let real = fs::canonicalize(&folder).unwrap();
        fs::remove_dir(&folder).unwrap();
        for kind in [
            EventKind::Modify(ModifyKind::Any),
            EventKind::Remove(notify::event::RemoveKind::Folder),
        ] {
            let event = notify::Event::new(kind).add_path(real.clone());
            service.collect(Ok(event));
        }
        service.report();
        assert!(!service.watched.contains_key(&real));
        assert!(service.watched.contains_key(real.parent().unwrap()));
    }

    #[test]
    fn notices_that_a_new_file_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        let (_watcher, _subscription, receiver) = subscribe(vec![watch(dir.path())]);
        // On macOS, news of the folder's creation can come late, and then it is watched again.
        write_until_reported(&receiver, &file, &[&file]);
        fs::remove_file(&file).unwrap();
        wait_until(&receiver, |all| {
            all.get(&file) == Some(&ChangeKind::Deleted)
        });
    }

    #[test]
    fn a_tree_includes_new_folders_but_not_ignored_ones() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join(".git")).unwrap();
        fs::write(root.join(".gitignore"), "/target\n").unwrap();
        fs::create_dir(root.join("target")).unwrap();
        let (_watcher, _subscription, receiver) = subscribe(vec![tree(root)]);

        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("a/b/early"), "").unwrap();
        wait_until(&receiver, |all| {
            all.get(&root.join("a/b/early")) == Some(&ChangeKind::Created)
        });
        fs::write(root.join("target/output"), "").unwrap();
        fs::write(root.join("a/b/late"), "").unwrap();
        wait_until(&receiver, |all| {
            if !WATCHES_TREES {
                assert!(!all.contains_key(&root.join("target/output")));
            }
            all.contains_key(&root.join("a/b/late"))
        });
    }

    #[cfg(unix)]
    #[test]
    fn uses_the_names_of_the_subscriber() {
        let dir = tempfile::tempdir().unwrap();
        let (real, link) = (dir.path().join("real"), dir.path().join("link"));
        fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let (_watcher, _subscription, receiver) = subscribe(vec![watch(&real), watch(&link)]);
        // On macOS, news of the folder's creation can come late, and then it is watched again.
        let (file, linked) = (real.join("file"), link.join("file"));
        write_until_reported(&receiver, &file, &[&file, &linked]);
    }

    #[test]
    fn a_batch_is_summed_up() {
        let kinds = |first, exists| {
            let mut pending = Pending::default();
            pending.add(PathBuf::from("file"), first);
            pending.add(PathBuf::from("file"), ChangeKind::Changed);
            let changes = pending.take(|_| exists);
            changes.paths.into_values().next()
        };
        let temporary = REPEATS_HISTORY.then_some(ChangeKind::Deleted);
        assert_eq!(kinds(ChangeKind::Created, false), temporary);
        assert_eq!(kinds(ChangeKind::Created, true), Some(ChangeKind::Created));
        assert_eq!(kinds(ChangeKind::Deleted, true), Some(ChangeKind::Changed));
        assert_eq!(kinds(ChangeKind::Changed, false), Some(ChangeKind::Deleted));
    }

    #[test]
    fn a_changed_folder_affects_what_is_inside() {
        let mut changes = FileChanges::default();
        changes
            .paths
            .insert(PathBuf::from("/a/b"), ChangeKind::Changed);
        assert!(changes.affect(Path::new("/a/b/c/d")));
        assert!(!changes.affect(Path::new("/a/bc")));
        assert!(!changes.affect(Path::new("/a")));
    }

    #[test]
    fn systems_that_watch_trees_use_few_watches() {
        let located = |folder: &str, root: Option<&str>| Located {
            watch: watch(Path::new(folder)),
            real: folder.into(),
            existing: folder.into(),
            root: root.map(PathBuf::from),
        };
        let watches = [
            located("/work/project/src/ui", Some("/work/project")),
            located("/work/project/src", Some("/work/project")),
            located("/work/project", Some("/work/project")),
            located("/elsewhere", Some("/elsewhere")),
        ];
        assert_eq!(
            folders_to_watch(watches.iter(), true),
            [
                (PathBuf::from("/work/project"), RecursiveMode::Recursive),
                (PathBuf::from("/elsewhere"), RecursiveMode::NonRecursive),
            ]
        );
        assert_eq!(folders_to_watch(watches.iter(), false).len(), 4);
    }
}
