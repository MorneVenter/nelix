//! Parses a document on another thread, so that drawing never waits for a large file.
//!
//! [`DocumentSyntax::current`] is the tree of the current text and waits for it, but not for long.
//! Code that runs for every key press or frame uses [`DocumentSyntax::recent`], which falls back
//! to the last finished tree and the changes made since.

use std::{
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use nelix_core::{
    Assoc, ChangeSet, Language, Rope, RopeSlice, Syntax,
    syntax::{HighlighterError, LanguageLoader as _, Loader, OverlayHighlights},
};
use parking_lot::{Condvar, Mutex};

/// How long after an edit [`DocumentSyntax::recent`] still waits for the new tree. Most files are
/// parsed within it, and it leaves half of a 16 ms frame for drawing.
const WAIT_AFTER_EDIT: Duration = Duration::from_millis(8);

#[derive(Debug, Clone, Copy)]
struct Limits {
    /// How long parsing may take, with all embedded languages. Nothing waits for it that long. It
    /// limits the memory that a huge file takes, which grows by about 150 MB for each second.
    parse: Duration,
    /// The same for updating a tree, which is followed by a full parse if it fails.
    update: Duration,
    /// How long after an edit [`DocumentSyntax::current`] still waits for the new tree. It counts
    /// from the edit, so a command that asks for every selection waits only once. Loading the
    /// language doesn't count: it happens once, and its time doesn't depend on the text.
    wait: Duration,
    /// How long after giving up on a text the next edit tries again. Until then, editing it
    /// doesn't start any parsing.
    retry: Duration,
}

const LIMITS: Limits = Limits {
    parse: Duration::from_secs(3),
    update: Duration::from_secs(2),
    wait: Duration::from_secs(1),
    retry: Duration::from_secs(60),
};

/// The syntax tree of a document's current text, which may still be being parsed.
#[derive(Debug)]
pub(super) struct DocumentSyntax {
    current: Arc<PendingTree>,
    requested_at: Instant,
    /// Trees of earlier versions of the text, oldest first: the last one that finished, and the
    /// one being parsed.
    earlier: Vec<EarlierTree>,
    parser: Arc<Parser>,
    wait: Duration,
}

#[derive(Debug)]
struct EarlierTree {
    tree: Arc<PendingTree>,
    text: Rope,
    /// From `text` to the current text.
    changes: ChangeSet,
}

impl DocumentSyntax {
    pub fn parse(text: Rope, language: Language, loader: Arc<Loader>, name: String) -> Self {
        Self::parse_with_limits(text, language, loader, name, LIMITS)
    }

    fn parse_with_limits(
        text: Rope,
        language: Language,
        loader: Arc<Loader>,
        name: String,
        limits: Limits,
    ) -> Self {
        let parser = Arc::new(Parser {
            language,
            name,
            limits,
            loaded_at: Pending::default(),
            queue: Mutex::new(Queue {
                running: true,
                ..Queue::default()
            }),
        });
        let current: Arc<PendingTree> = Arc::default();
        let tree = current.clone();
        parser.clone().spawn(loader, move |parser, loader| {
            parser.loaded_at.finish_with(|| {
                loader.get_config(parser.language);
                Some(Instant::now())
            });
            tree.finish_with(|| parser.parse(&text, loader));
        });
        Self {
            current,
            requested_at: Instant::now(),
            earlier: Vec::new(),
            parser,
            wait: limits.wait,
        }
    }

    /// Parses again after `changes` turned `old_text` into `text`.
    pub fn update(
        &mut self,
        old_text: &Rope,
        text: &Rope,
        changes: &ChangeSet,
        loader: Arc<Loader>,
    ) {
        if matches!(self.current.get(), Some(None)) && !self.parser.queue.lock().may_retry() {
            return;
        }

        for earlier in &mut self.earlier {
            let since = std::mem::take(&mut earlier.changes);
            earlier.changes = since.compose(changes.clone());
        }
        self.requested_at = Instant::now();
        let base = std::mem::take(&mut self.current);

        let mut queue = self.parser.queue.lock();
        if let Some(next) = &mut queue.next {
            // It hasn't started, so parse for both edits at once. Its tree will never exist.
            next.changes = std::mem::take(&mut next.changes).compose(changes.clone());
            next.text = text.clone();
            next.tree = self.current.clone();
        } else {
            self.earlier.push(EarlierTree {
                tree: base.clone(),
                text: old_text.clone(),
                changes: changes.clone(),
            });
            queue.next = Some(Update {
                base,
                old_text: old_text.clone(),
                changes: changes.clone(),
                text: text.clone(),
                tree: self.current.clone(),
            });
        }
        let has_tree = |it: &EarlierTree| matches!(it.tree.get(), Some(Some(_)));
        if let Some(newest) = self.earlier.iter().rposition(has_tree) {
            queue.discarded.extend(self.earlier.drain(..newest));
        }
        if !queue.running {
            queue.running = true;
            self.parser.clone().spawn(loader, |_, _| {});
        }
    }

    /// The tree of the current text. Waits for it to be parsed, up to [`Limits::wait`].
    pub fn current(&self) -> Option<&Syntax> {
        if self.current.get().is_none() {
            let loaded_at = *self.parser.loaded_at.wait(None)?;
            let start = loaded_at.map_or(self.requested_at, |at| at.max(self.requested_at));
            self.current.wait(Some(start + self.wait));
        }
        self.current.get()?.as_ref()
    }

    /// The newest tree that is ready, or that will be very soon.
    pub fn recent(&self) -> Option<RecentSyntax<'_>> {
        if let Some(syntax) = self.current.wait(Some(self.requested_at + WAIT_AFTER_EDIT)) {
            return syntax.as_ref().map(|syntax| RecentSyntax {
                syntax,
                since: None,
            });
        }
        self.earlier.iter().rev().find_map(|earlier| {
            let syntax = earlier.tree.get()?.as_ref()?;
            Some(RecentSyntax {
                syntax,
                since: Some(Since {
                    text: &earlier.text,
                    changes: &earlier.changes,
                    undo: earlier.changes.invert(&earlier.text),
                }),
            })
        })
    }
}

/// A syntax tree that may belong to a slightly older version of a document's text.
///
/// Its byte offsets are only valid in [`Self::text`].
pub struct RecentSyntax<'a> {
    pub syntax: &'a Syntax,
    since: Option<Since<'a>>,
}

struct Since<'a> {
    text: &'a Rope,
    changes: &'a ChangeSet,
    undo: ChangeSet,
}

impl<'a> RecentSyntax<'a> {
    /// The text that the tree was made from.
    pub fn text(&self, current: RopeSlice<'a>) -> RopeSlice<'a> {
        self.since.as_ref().map_or(current, |it| it.text.slice(..))
    }

    /// Where a character of the current text is in the tree's text.
    pub fn to_tree(&self, char_idx: usize) -> usize {
        self.since
            .as_ref()
            .map_or(char_idx, |it| it.undo.map_pos(char_idx, Assoc::Before))
    }

    /// Where a character of the tree's text is in the current text. Inserted text belongs to
    /// what comes before it, so that a word keeps its color while it is typed.
    pub fn to_current(&self, char_idx: usize) -> usize {
        self.since
            .as_ref()
            .map_or(char_idx, |it| it.changes.map_pos(char_idx, Assoc::After))
    }

    /// Moves highlights computed in the tree's text to where they are in the current text.
    pub fn overlay_to_current(&self, mut highlights: OverlayHighlights) -> OverlayHighlights {
        let Some(since) = &self.since else {
            return highlights;
        };
        // Text inserted next to a highlight isn't part of it, and a deleted one becomes empty.
        let keep = |range: &mut Range<usize>| {
            range.start = since.changes.map_pos(range.start, Assoc::After);
            range.end = since.changes.map_pos(range.end, Assoc::Before);
            range.start < range.end
        };
        match &mut highlights {
            OverlayHighlights::Homogeneous { ranges, .. } => ranges.retain_mut(keep),
            OverlayHighlights::Heterogenous { highlights } => {
                highlights.retain_mut(|(_, range)| keep(range))
            }
        }
        highlights
    }

    /// [`Self::to_tree`] for the ends of a byte range.
    pub fn byte_range_to_tree(&self, current: RopeSlice<'a>, range: Range<usize>) -> Range<usize> {
        let Some(since) = &self.since else {
            return range;
        };
        let to_tree = |byte| {
            let char_idx = self.to_tree(current.byte_to_char(byte));
            since.text.char_to_byte(char_idx)
        };
        to_tree(range.start)..to_tree(range.end)
    }
}

/// `None` means that the text couldn't be parsed.
type PendingTree = Pending<Option<Syntax>>;

/// A value that another thread fills in.
#[derive(Debug, Default)]
struct Pending<T> {
    value: OnceLock<T>,
    finished: Mutex<bool>,
    on_finish: Condvar,
}

impl<T: Default> Pending<T> {
    fn get(&self) -> Option<&T> {
        self.value.get()
    }

    /// Returns `None` if there is no result by `deadline`.
    fn wait(&self, deadline: Option<Instant>) -> Option<&T> {
        if self.get().is_none() {
            let mut finished = self.finished.lock();
            while !*finished {
                match deadline {
                    Some(deadline) => {
                        if self
                            .on_finish
                            .wait_until(&mut finished, deadline)
                            .timed_out()
                        {
                            break;
                        }
                    }
                    None => self.on_finish.wait(&mut finished),
                }
            }
        }
        self.get()
    }

    fn finish_with(&self, compute: impl FnOnce() -> T) {
        // Someone may be waiting, so there has to be a result even if this panics.
        let value = catch_unwind(AssertUnwindSafe(compute)).unwrap_or_default();
        let _ = self.value.set(value);
        *self.finished.lock() = true;
        self.on_finish.notify_all();
    }
}

/// Parses the versions of one document, one after the other.
#[derive(Debug)]
struct Parser {
    language: Language,
    /// The document's name, for the log.
    name: String,
    limits: Limits,
    /// When the grammar and its queries were ready.
    loaded_at: Pending<Option<Instant>>,
    queue: Mutex<Queue>,
}

#[derive(Debug, Default)]
struct Queue {
    running: bool,
    next: Option<Update>,
    /// Trees that nothing needs anymore. Freeing a large one takes longer than drawing a frame,
    /// so the parser's thread does it.
    discarded: Vec<EarlierTree>,
    /// When to try again after parsing took too long. `None` if it never will, because the
    /// language can't be parsed at all.
    retry_at: Option<Instant>,
}

impl Queue {
    fn may_retry(&self) -> bool {
        self.retry_at.is_some_and(|at| at <= Instant::now())
    }
}

#[derive(Debug)]
struct Update {
    base: Arc<PendingTree>,
    old_text: Rope,
    changes: ChangeSet,
    text: Rope,
    tree: Arc<PendingTree>,
}

impl Parser {
    /// Runs `first` and then the queued updates on a new thread.
    fn spawn(
        self: Arc<Self>,
        loader: Arc<Loader>,
        first: impl FnOnce(&Self, &Loader) + Send + 'static,
    ) {
        let request_redraw = nelix_event::redraw_requester();
        let work = move || {
            first(&self, &loader);
            request_redraw();
            loop {
                let (update, discarded) = {
                    let mut queue = self.queue.lock();
                    let discarded = std::mem::take(&mut queue.discarded);
                    if queue.next.is_none() && discarded.is_empty() {
                        queue.running = false;
                        return;
                    }
                    (queue.next.take(), discarded)
                };
                if let Some(update) = update {
                    update.tree.finish_with(|| self.update(&update, &loader));
                    request_redraw();
                }
                drop(discarded);
            }
        };
        std::thread::spawn(work);
    }

    fn update(&self, update: &Update, loader: &Loader) -> Option<Syntax> {
        let Some(base) = update.base.wait(None)?.as_ref() else {
            // The earlier text took too long, and this one is most likely as slow.
            let may_retry = self.queue.lock().may_retry();
            return may_retry
                .then(|| self.parse(&update.text, loader))
                .flatten();
        };
        let mut syntax = base.clone();
        match syntax.update(
            update.old_text.slice(..),
            update.text.slice(..),
            &update.changes,
            self.limits.update,
            loader,
        ) {
            Ok(()) => Some(syntax),
            Err(err) => {
                log::warn!("Parsing '{}' again from the start: {err}", self.name);
                self.parse(&update.text, loader)
            }
        }
    }

    /// Parses `text` from the start.
    fn parse(&self, text: &Rope, loader: &Loader) -> Option<Syntax> {
        self.queue.lock().retry_at = None;
        let result = Syntax::with_timeout(text.slice(..), self.language, self.limits.parse, loader);
        let err = match result {
            Ok(syntax) => return Some(syntax),
            Err(err) => err,
        };
        // `NoRootConfig` means that there was an issue loading the language/syntax config for the
        // root language of the document. An error must have already been logged by
        // `LanguageData::syntax_config`.
        if err != HighlighterError::NoRootConfig {
            log::warn!("Error building syntax for '{}': {err}", self.name);
        }
        if err == HighlighterError::Timeout {
            self.queue.lock().retry_at = Some(Instant::now() + self.limits.retry);
        }
        None
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use nelix_core::Transaction;

    fn rust(text: &Rope) -> (DocumentSyntax, Arc<Loader>) {
        let loader = Arc::new(nelix_core::config::default_lang_loader());
        let language = loader.language_for_name("rust").unwrap();
        let syntax = DocumentSyntax::parse(text.clone(), language, loader.clone(), String::new());
        (syntax, loader)
    }

    #[test]
    fn waiting_gives_the_tree_of_the_current_text() {
        let mut text = Rope::from("fn main() {}\n");
        let (mut syntax, loader) = rust(&text);
        for i in 0..50 {
            let old_text = text.clone();
            let insert = format!("fn f{i}() {{}}\n");
            let edit = Transaction::change(
                &old_text,
                [(0, 0, Some(insert.as_str().into()))].into_iter(),
            );
            assert!(edit.apply(&mut text));
            syntax.update(&old_text, &text, edit.changes(), loader.clone());
            assert!(syntax.earlier.len() <= 2, "earlier trees must not pile up");
        }
        let root = syntax.current().unwrap().tree().root_node();
        assert_eq!(root.end_byte() as usize, text.len_bytes());
        assert_eq!(root.child_count(), 51);
        assert!(syntax.recent().unwrap().since.is_none());
    }

    #[test]
    fn the_parser_frees_old_trees() {
        let mut text = Rope::from("fn main() {}\n");
        let (mut syntax, loader) = rust(&text);
        let first = Arc::downgrade(&syntax.current);
        for _ in 0..2 {
            finished(&syntax).unwrap();
            insert_letter(&mut syntax, &mut text, &loader);
        }
        finished(&syntax).unwrap();
        while syntax.parser.queue.lock().running {
            std::thread::yield_now();
        }
        assert!(syntax.parser.queue.lock().discarded.is_empty());
        assert!(first.upgrade().is_none());
    }

    /// Too long to be parsed without checking the limit.
    fn long_text() -> Rope {
        Rope::from("fn main() { let word = 1; }\n".repeat(2_000))
    }

    fn insert_letter(syntax: &mut DocumentSyntax, text: &mut Rope, loader: &Arc<Loader>) {
        let old_text = text.clone();
        let edit = Transaction::change(&old_text, [(3, 3, Some("x".into()))].into_iter());
        assert!(edit.apply(text));
        syntax.update(&old_text, text, edit.changes(), loader.clone());
    }

    fn rust_with_limits(text: &Rope, limits: Limits) -> (DocumentSyntax, Arc<Loader>) {
        let loader = Arc::new(nelix_core::config::default_lang_loader());
        let language = loader.language_for_name("rust").unwrap();
        let syntax = DocumentSyntax::parse_with_limits(
            text.clone(),
            language,
            loader.clone(),
            String::new(),
            limits,
        );
        (syntax, loader)
    }

    /// Waits without the limit of [`DocumentSyntax::current`].
    fn finished(syntax: &DocumentSyntax) -> Option<&Syntax> {
        syntax.current.wait(None).unwrap().as_ref()
    }

    #[test]
    fn a_text_that_was_too_slow_is_parsed_again_after_a_later_edit() {
        let mut text = long_text();
        let limits = Limits {
            parse: Duration::ZERO,
            retry: Duration::ZERO,
            ..LIMITS
        };
        let (mut syntax, loader) = rust_with_limits(&text, limits);
        assert!(finished(&syntax).is_none());

        // The next text is fast enough. The thread that gave up may not have let go yet.
        let parser = loop {
            match Arc::get_mut(&mut syntax.parser) {
                Some(parser) => break parser,
                None => std::thread::yield_now(),
            }
        };
        parser.limits.parse = LIMITS.parse;
        let old_text = text.clone();
        let edit = Transaction::change(&old_text, [(28, text.len_chars(), None)].into_iter());
        assert!(edit.apply(&mut text));
        syntax.update(&old_text, &text, edit.changes(), loader);
        let root = finished(&syntax).unwrap().tree().root_node();
        assert_eq!(root.end_byte() as usize, text.len_bytes());
    }

    #[test]
    fn a_text_that_is_too_slow_is_not_parsed_for_every_edit() {
        let mut text = long_text();
        let limits = Limits {
            parse: Duration::ZERO,
            ..LIMITS
        };
        let (mut syntax, loader) = rust_with_limits(&text, limits);
        assert!(finished(&syntax).is_none());
        for _ in 0..10 {
            insert_letter(&mut syntax, &mut text, &loader);
            // A new parse would be unfinished here, or running.
            assert!(matches!(syntax.current.get(), Some(None)));
            assert!(syntax.parser.queue.lock().next.is_none());
        }
        assert!(syntax.earlier.is_empty());
    }

    #[test]
    fn a_failed_update_is_followed_by_a_full_parse() {
        let mut text = Rope::from("fn main() {}\n");
        let limits = Limits {
            update: Duration::ZERO,
            ..LIMITS
        };
        let (mut syntax, loader) = rust_with_limits(&text, limits);
        finished(&syntax).unwrap();
        let old_text = text.clone();
        let added = long_text().to_string();
        let edit = Transaction::change(&old_text, [(0, 0, Some(added.into()))].into_iter());
        assert!(edit.apply(&mut text));
        syntax.update(&old_text, &text, edit.changes(), loader);
        let root = finished(&syntax).unwrap().tree().root_node();
        assert_eq!(root.end_byte() as usize, text.len_bytes());
    }

    #[test]
    fn a_command_does_not_wait_for_a_slow_parse() {
        let text = long_text();
        let limits = Limits {
            wait: Duration::ZERO,
            ..LIMITS
        };
        let (mut syntax, _) = rust_with_limits(&text, limits);
        syntax.parser.loaded_at.wait(None);
        // A tree that no thread will finish.
        syntax.current = Arc::default();
        assert!(syntax.current().is_none());
    }

    #[test]
    fn an_earlier_tree_maps_positions() {
        let old_text = Rope::from("let word = 1;\n");
        let (syntax, _) = rust(&old_text);
        let edit = Transaction::change(
            &old_text,
            [(0, 0, Some("é".into())), (8, 8, Some("s".into()))].into_iter(),
        );
        let mut text = old_text.clone();
        assert!(edit.apply(&mut text));
        let recent = RecentSyntax {
            syntax: syntax.current().unwrap(),
            since: Some(Since {
                text: &old_text,
                changes: edit.changes(),
                undo: edit.changes().invert(&old_text),
            }),
        };
        // The end of `word` is after the letter added to it.
        assert_eq!(recent.to_current(8), 10);
        assert_eq!(recent.to_tree(10), 8);
        assert_eq!(recent.byte_range_to_tree(text.slice(..), 2..11), 0..8);

        let highlight = nelix_core::syntax::Highlight::new(0);
        let highlights = OverlayHighlights::Homogeneous {
            highlight,
            ranges: vec![0..3, 4..8],
        };
        let OverlayHighlights::Homogeneous { ranges, .. } = recent.overlay_to_current(highlights)
        else {
            unreachable!()
        };
        assert_eq!(ranges, [1..4, 5..9]);
    }
}
