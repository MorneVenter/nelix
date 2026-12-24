//! Parses a document on another thread, so that drawing never waits for a large file.
//!
//! [`DocumentSyntax::current`] is the tree of the current text and waits for it. Code that runs
//! for every key press or frame uses [`DocumentSyntax::recent`], which falls back to the last
//! finished tree and the changes made since.

use std::{
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use nelix_core::{
    Assoc, ChangeSet, Language, Rope, RopeSlice, Syntax,
    syntax::{HighlighterError, Loader, OverlayHighlights},
};
use parking_lot::{Condvar, Mutex};

/// How long after an edit [`DocumentSyntax::recent`] still waits for the new tree. Most files are
/// parsed within it, and it leaves half of a 16 ms frame for drawing.
const WAIT_AFTER_EDIT: Duration = Duration::from_millis(8);

/// The syntax tree of a document's current text, which may still be being parsed.
#[derive(Debug)]
pub(super) struct DocumentSyntax {
    current: Arc<PendingTree>,
    requested_at: Instant,
    /// Trees of earlier versions of the text, oldest first: the last one that finished, and the
    /// one being parsed.
    earlier: Vec<EarlierTree>,
    queue: Arc<Mutex<Queue>>,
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
        let syntax = Self {
            current: Arc::default(),
            requested_at: Instant::now(),
            earlier: Vec::new(),
            queue: Arc::default(),
        };
        let tree = syntax.current.clone();
        syntax.queue.lock().running = true;
        spawn(syntax.queue.clone(), loader.clone(), move || {
            tree.finish_with(|| {
                Syntax::new(text.slice(..), language, &loader)
                    .map_err(|err| {
                        // `NoRootConfig` means that there was an issue loading the language/syntax
                        // config for the root language of the document. An error must have already
                        // been logged by `LanguageData::syntax_config`.
                        if err != HighlighterError::NoRootConfig {
                            log::warn!("Error building syntax for '{name}': {err}");
                        }
                    })
                    .ok()
            });
        });
        syntax
    }

    /// Parses again after `changes` turned `old_text` into `text`.
    pub fn update(
        &mut self,
        old_text: &Rope,
        text: &Rope,
        changes: &ChangeSet,
        loader: Arc<Loader>,
    ) {
        if matches!(self.current.get(), Some(None)) {
            // The text can't be parsed, so there is nothing to update.
            return;
        }

        for earlier in &mut self.earlier {
            let since = std::mem::take(&mut earlier.changes);
            earlier.changes = since.compose(changes.clone());
        }
        self.requested_at = Instant::now();
        let base = std::mem::take(&mut self.current);

        let mut queue = self.queue.lock();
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
        if let Some(newest) = self.earlier.iter().rposition(|it| it.tree.get().is_some()) {
            self.earlier.drain(..newest);
        }
        if !queue.running {
            queue.running = true;
            spawn(self.queue.clone(), loader, || {});
        }
    }

    /// The tree of the current text. Waits for it to be parsed.
    pub fn current(&self) -> Option<&Syntax> {
        self.current.wait(None)?
    }

    /// The newest tree that is ready, or that will be very soon.
    pub fn recent(&self) -> Option<RecentSyntax<'_>> {
        if let Some(syntax) = self.current.wait(Some(self.requested_at + WAIT_AFTER_EDIT)) {
            return syntax.map(|syntax| RecentSyntax {
                syntax,
                since: None,
            });
        }
        self.earlier.iter().rev().find_map(|earlier| {
            let syntax = earlier.tree.get()??;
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

/// A tree that another thread fills in. `None` means that the text couldn't be parsed.
#[derive(Debug, Default)]
struct PendingTree {
    tree: OnceLock<Option<Syntax>>,
    finished: Mutex<bool>,
    on_finish: Condvar,
}

impl PendingTree {
    fn get(&self) -> Option<Option<&Syntax>> {
        self.tree.get().map(Option::as_ref)
    }

    /// Returns `None` if there is no result by `deadline`.
    fn wait(&self, deadline: Option<Instant>) -> Option<Option<&Syntax>> {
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

    fn finish_with(&self, parse: impl FnOnce() -> Option<Syntax>) {
        // Someone may be waiting, so there has to be a result even if parsing panics.
        let syntax = catch_unwind(AssertUnwindSafe(parse)).unwrap_or_default();
        let _ = self.tree.set(syntax);
        *self.finished.lock() = true;
        self.on_finish.notify_all();
    }
}

#[derive(Debug, Default)]
struct Queue {
    running: bool,
    next: Option<Update>,
}

#[derive(Debug)]
struct Update {
    base: Arc<PendingTree>,
    old_text: Rope,
    changes: ChangeSet,
    text: Rope,
    tree: Arc<PendingTree>,
}

impl Update {
    fn run(self, loader: &Loader) {
        self.tree.finish_with(|| {
            let mut syntax = self.base.wait(None)??.clone();
            match syntax.update(
                self.old_text.slice(..),
                self.text.slice(..),
                &self.changes,
                loader,
            ) {
                Ok(()) => Some(syntax),
                Err(err) => {
                    log::error!("TS parser failed, disabling TS for the current buffer: {err}");
                    None
                }
            }
        });
    }
}

/// Runs `first` and then the queued updates on a new thread.
fn spawn(queue: Arc<Mutex<Queue>>, loader: Arc<Loader>, first: impl FnOnce() + Send + 'static) {
    let request_redraw = nelix_event::redraw_requester();
    let work = move || {
        first();
        request_redraw();
        loop {
            let update = {
                let mut queue = queue.lock();
                let Some(update) = queue.next.take() else {
                    queue.running = false;
                    return;
                };
                update
            };
            update.run(&loader);
            request_redraw();
        }
    };
    std::thread::spawn(work);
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
