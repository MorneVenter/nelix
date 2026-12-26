//! The file tree beside the splits: its keys, mouse events and focus.
//!
//! What it shows is decided in `nelix_view::file_tree`, and `handlers/file_tree.rs` reads that from
//! the file system.

mod drawing;
mod operations;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use nelix_core::movement::Direction;
use nelix_loader::workspace_trust::TrustQuery;
use nelix_view::{
    Editor,
    document::Mode,
    editor::{Action, FileTreePosition},
    file_tree::{FileTree, git::Changes, listing::Contents, listing::Entry},
    graphics::Rect,
    handlers::file_tree::FileTreeEvent,
    info::Info,
    input::{KeyEvent, MouseButton, MouseEvent, MouseEventKind},
    keyboard::KeyCode,
    tree::Side,
};

use crate::{
    commands::{Context, MappableCommand},
    ctrl, key,
    keymap::{KeyTrie, Keymaps},
};
use operations::Clipboard;

const DEFAULT_WIDTH: u16 = 32;
const DEFAULT_FLOATING_WIDTH: u16 = 64;
/// The narrowest that it can be made. The layout doesn't show a narrower one.
const MIN_WIDTH: u16 = 12;
const MAX_WIDTH: u16 = 200;
const RESIZE_STEP: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Editor,
    Tree,
    /// The editor gets the keys, but it isn't known yet whether they are about the tree.
    Passing,
}

/// A key that needs another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prefix {
    Goto,
    Window,
    Next,
    Previous,
}

/// What the mouse button was pressed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Border,
    Inside,
}

pub struct FileTreePanel {
    /// Kept while the tree is closed, to look the same when it is opened again.
    tree: Option<FileTree>,
    is_shown: bool,
    focus: Focus,
    /// The width that the user wants. It can get less in a narrow terminal.
    width: u16,
    /// The same for the floating window, which has room for more.
    floating_width: u16,
    scroll: usize,
    prefix: Option<Prefix>,
    pressed: Option<Pressed>,
    /// Whether keys go to the filter.
    is_typing: bool,
    /// Whether the files for the filter are being read.
    is_indexing: bool,
    clipboard: Option<Clipboard>,
    changes: Changes,
    trust_full: bool,
    /// The folders that were last asked for.
    requested: HashSet<PathBuf>,
}

impl Default for FileTreePanel {
    fn default() -> Self {
        Self {
            tree: None,
            is_shown: false,
            focus: Focus::Editor,
            width: DEFAULT_WIDTH,
            floating_width: DEFAULT_FLOATING_WIDTH,
            scroll: 0,
            prefix: None,
            pressed: None,
            is_typing: false,
            is_indexing: false,
            clipboard: None,
            changes: Changes::new(),
            trust_full: false,
            requested: HashSet::new(),
        }
    }
}

fn position(editor: &Editor) -> FileTreePosition {
    editor.config().file_tree_position
}

/// The workspace that Nelix was started in, or that of the current file if it is in another one.
fn workspace(editor: &Editor) -> PathBuf {
    let (root, _) = nelix_loader::find_workspace();
    if let Some(folder) = doc!(editor).path().and_then(Path::parent)
        && !folder.starts_with(&root)
        && let (other, false) = nelix_loader::find_workspace_in(folder)
    {
        return other;
    }
    root
}

impl FileTreePanel {
    /// Opens the tree, goes to it if it is open, or closes it if it has the focus.
    pub fn toggle(&mut self, editor: &mut Editor) {
        if self.is_shown && self.focus != Focus::Editor {
            self.close(editor);
            return;
        }
        if !self.is_shown {
            self.open(editor);
        }
        self.focus(editor);
        self.reveal_document(editor);
    }

    fn open(&mut self, editor: &mut Editor) {
        let root = workspace(editor);
        self.trust_full = editor
            .workspace_trust
            .query(&root, TrustQuery::Git)
            .is_trusted();
        if self.tree.as_ref().is_none_or(|tree| tree.root() != root) {
            self.tree = Some(FileTree::new(root));
            self.changes.clear();
            self.scroll = 0;
        }
        self.is_shown = true;
        self.make_room(editor);
        self.request_folders(editor);
    }

    fn close(&mut self, editor: &mut Editor) {
        self.is_shown = false;
        self.requested.clear();
        self.stop_typing();
        if let Some(tree) = &mut self.tree {
            tree.clear_filter();
        }
        self.unfocus();
        self.make_room(editor);
        let _ = editor.handlers.file_tree.send(FileTreeEvent::Closed);
    }

    /// Reserves the columns that the tree needs beside the splits, also after its position
    /// changed.
    pub(crate) fn make_room(&self, editor: &mut Editor) {
        let (side, width) = match position(editor) {
            FileTreePosition::Left => (Side::Left, self.width),
            FileTreePosition::Right => (Side::Right, self.width),
            FileTreePosition::Floating => (Side::Left, 0),
        };
        editor.set_sidebar(side, if self.is_shown { width } else { 0 });
    }

    pub fn focus(&mut self, editor: &mut Editor) {
        if !self.is_shown {
            return;
        }
        self.focus = Focus::Tree;
        if editor.mode() == Mode::Insert {
            editor.enter_normal_mode();
        }
    }

    fn unfocus(&mut self) {
        self.focus = Focus::Editor;
        self.prefix = None;
        self.is_typing = false;
    }

    fn stop_typing(&mut self) {
        self.is_typing = false;
        self.is_indexing = false;
    }

    pub fn is_focused(&self) -> bool {
        self.focus == Focus::Tree
    }

    /// Whether the editor is handling keys that were pressed in the tree.
    pub fn has_passed_keys(&self) -> bool {
        self.focus == Focus::Passing
    }

    /// The editor handled the keys that were passed on. They were about the text, unless they
    /// changed the focus themselves or were cancelled.
    pub fn passed_keys_done(&mut self, cancelled: bool) {
        if self.focus == Focus::Passing {
            self.focus = if cancelled {
                Focus::Tree
            } else {
                Focus::Editor
            };
        }
    }

    /// Where the tree is. If it floats or has no room beside the splits, it covers them while it
    /// has the focus.
    fn area(&self, editor: &Editor) -> Option<Rect> {
        if !self.is_shown {
            return None;
        }
        if let Some(beside) = editor.tree.sidebar_area() {
            return Some(beside);
        }
        let area = editor.tree.area();
        (self.focus != Focus::Editor).then(|| match position(editor) {
            FileTreePosition::Floating => floating_area(area, self.floating_width),
            FileTreePosition::Left | FileTreePosition::Right => area,
        })
    }

    /// The selected document is another one now.
    pub fn follow_document(&mut self, editor: &mut Editor) {
        if self.is_shown && self.focus == Focus::Editor {
            self.reveal_document(editor);
        }
    }

    fn reveal_document(&mut self, editor: &mut Editor) {
        let Some(path) = editor
            .tree
            .try_get(editor.tree.focus)
            .and_then(|view| editor.document(view.doc)?.path())
        else {
            return;
        };
        if let Some(tree) = &mut self.tree
            && tree.filter().is_none()
        {
            tree.reveal(path);
            self.request_folders(editor);
        }
    }

    /// Lets the handler know which folders to read and watch, if these are others now.
    fn request_folders(&mut self, editor: &Editor) {
        let Some(tree) = self.tree.as_ref().filter(|_| self.is_shown) else {
            return;
        };
        let folders = tree.open_folders();
        if folders != self.requested {
            self.requested = folders.clone();
            let _ = editor.handlers.file_tree.send(FileTreeEvent::Shown {
                root: tree.root().to_owned(),
                folders,
                trust_full: self.trust_full,
            });
        }
        if tree.needs_index() && !self.is_indexing {
            self.request_index(editor);
        }
    }

    fn request_index(&mut self, editor: &Editor) {
        if let Some(tree) = &self.tree {
            self.is_indexing = true;
            let _ = editor.handlers.file_tree.send(FileTreeEvent::Filtered {
                root: tree.root().to_owned(),
                include_hidden: tree.shows_hidden(),
            });
        }
    }

    /// Takes what was read from folders. A folder without contents can't be read.
    pub(crate) fn set_contents(
        &mut self,
        editor: &mut Editor,
        root: &Path,
        news: Vec<(PathBuf, Option<Vec<Entry>>)>,
        error: Option<String>,
    ) {
        let Some(tree) = self.tree.as_mut().filter(|tree| tree.root() == root) else {
            return;
        };
        for (folder, entries) in news {
            if entries.is_none() && folder != root {
                // The handler has already forgotten it.
                self.requested.remove(&folder);
            }
            tree.set_contents(folder, entries);
        }
        if let Some(error) = error {
            editor.set_error(error);
        }
        if tree.filter().is_some() && !self.is_indexing {
            self.request_index(editor);
        }
        self.request_folders(editor);
    }

    /// Takes everything there is, for the filter.
    pub(crate) fn set_index(
        &mut self,
        editor: &Editor,
        root: &Path,
        include_hidden: bool,
        index: Contents,
    ) {
        self.is_indexing = false;
        if let Some(tree) = &mut self.tree
            && tree.root() == root
            && tree.shows_hidden() == include_hidden
        {
            tree.set_index(index);
        }
        // It may have been for another choice.
        self.request_folders(editor);
    }

    pub(crate) fn set_changes(&mut self, changes: Changes) {
        self.changes = changes;
    }

    /// Handles a key if the tree has the focus. Returns whether it did.
    pub fn handle_key(&mut self, key: KeyEvent, keymaps: &Keymaps, cx: &mut Context) -> bool {
        if self.focus != Focus::Tree || self.tree.is_none() {
            return false;
        }
        if self.is_typing {
            self.type_in_filter(key);
        } else if let Some(prefix) = self.prefix.take() {
            self.finish_prefix(prefix, key, cx);
        } else if is_for_editor(key, keymaps) {
            self.focus = Focus::Passing;
            return false;
        } else {
            self.run_key(key, cx);
        }
        self.request_folders(cx.editor);
        true
    }

    /// What the next key can do.
    pub fn key_hints(&self, editor: &Editor) -> Option<Info> {
        match self.prefix? {
            Prefix::Goto => Some(Info::new(
                "Goto",
                &[("g", "First item"), ("e", "Last item")],
            )),
            Prefix::Next => Some(Info::new("Next", &[("g", "Next changed file")])),
            Prefix::Previous => Some(Info::new("Previous", &[("g", "Previous changed file")])),
            Prefix::Window => Some(Info::new(
                "Window",
                &[
                    match position(editor) {
                        FileTreePosition::Right => ("h, left", "Go to the editor"),
                        _ => ("l, right", "Go to the editor"),
                    },
                    ("w, C-w", "Go to the next view"),
                    ("q, C-q", "Close the file tree"),
                ],
            )),
        }
    }

    fn finish_prefix(&mut self, prefix: Prefix, key: KeyEvent, cx: &mut Context) {
        let position = position(cx.editor);
        let Some(tree) = &mut self.tree else {
            return;
        };
        match (prefix, key) {
            (Prefix::Goto, key!('g')) => tree.select(0),
            (Prefix::Goto, key!('e')) => tree.select(usize::MAX),
            (Prefix::Window, key!('l') | ctrl!('l') | key!(Right))
                if position != FileTreePosition::Right =>
            {
                self.unfocus()
            }
            (Prefix::Window, key!('h') | ctrl!('h') | key!(Left))
                if position == FileTreePosition::Right =>
            {
                self.unfocus()
            }
            (Prefix::Window, key!('w') | ctrl!('w')) => {
                self.unfocus();
                let first = cx.editor.tree.traverse().next().map(|(id, _)| id);
                if let Some(first) = first {
                    cx.editor.focus(first);
                }
            }
            (Prefix::Window, key!('q') | ctrl!('q')) => self.close(cx.editor),
            (Prefix::Next, key!('g')) => {
                let was_found = tree.select_change(&self.changes, Direction::Forward);
                if !was_found {
                    cx.editor.set_status("No more changed files below");
                }
            }
            (Prefix::Previous, key!('g')) => {
                let was_found = tree.select_change(&self.changes, Direction::Backward);
                if !was_found {
                    cx.editor.set_status("No more changed files above");
                }
            }
            _ => (),
        }
    }

    fn run_key(&mut self, key: KeyEvent, cx: &mut Context) {
        let page = self.rows_area(cx.editor).height.max(1) as usize;
        let Some(tree) = &mut self.tree else {
            return;
        };
        match key {
            key!('j') | key!(Down) | ctrl!('n') => tree.move_down(1),
            key!('k') | key!(Up) | ctrl!('p') => tree.move_up(1),
            ctrl!('d') => tree.move_down(page.div_ceil(2)),
            ctrl!('u') => tree.move_up(page.div_ceil(2)),
            ctrl!('f') | key!(PageDown) => tree.move_down(page),
            ctrl!('b') | key!(PageUp) => tree.move_up(page),
            key!('G') | key!(End) => tree.select(usize::MAX),
            key!(Home) => tree.select(0),
            key!('g') => self.prefix = Some(Prefix::Goto),
            ctrl!('w') => self.prefix = Some(Prefix::Window),
            key!(']') => self.prefix = Some(Prefix::Next),
            key!('[') => self.prefix = Some(Prefix::Previous),

            key!('h') | key!(Left) => tree.close_selected(),
            key!('l') | key!(Right) if tree.selected_row().is_folder => tree.open_selected(),
            key!('o') | key!(Enter) if tree.selected_row().is_folder => tree.toggle_selected(),
            key!('P') => tree.select_parent(),
            key!('W') => tree.close_all(),
            key!('E') => tree.open_all_in_selected(),
            key!('l') | key!(Right) | key!('o') | key!(Enter) => {
                self.open_file(cx.editor, Action::Replace)
            }
            key!('s') => self.open_file(cx.editor, Action::HorizontalSplit),
            key!('S') => self.open_file(cx.editor, Action::VerticalSplit),

            key!('v') => {
                tree.toggle_mark();
                tree.move_down(1);
            }
            key!('.') => tree.toggle_hidden(),
            key!('/') => {
                self.is_typing = true;
                let query = tree.filter().unwrap_or_default().to_owned();
                tree.set_filter(&query);
            }
            key!('<') => {
                let width = self.current_width(cx.editor);
                self.set_width(width.saturating_sub(RESIZE_STEP), cx.editor)
            }
            key!('>') => {
                let width = self.current_width(cx.editor);
                self.set_width(width.saturating_add(RESIZE_STEP), cx.editor)
            }

            key!('a') => self.create(cx),
            key!('r') => self.rename(cx),
            key!('y') | key!('c') => self.copy(cx.editor),
            key!('x') => self.cut(cx.editor),
            key!('p') => self.paste(cx),
            key!('d') => self.trash(cx),
            key!('D') => self.delete(cx),
            key!('Y') => self.copy_path(cx.editor),
            key!('?') => cx.push_layer(Box::new(drawing::KeyHelp::new(cx.editor))),

            key!(Esc) if tree.filter().is_some() => tree.clear_filter(),
            key!('q') => self.close(cx.editor),
            key!(Esc) => self.unfocus(),
            _ => (),
        }
    }

    fn type_in_filter(&mut self, key: KeyEvent) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let mut query = tree.filter().unwrap_or_default().to_owned();
        match key {
            key!(Esc) | ctrl!('c') => {
                tree.clear_filter();
                self.stop_typing();
                return;
            }
            key!(Enter) => {
                if query.trim().is_empty() {
                    tree.clear_filter();
                }
                self.is_typing = false;
                return;
            }
            key!(Down) | ctrl!('n') => return tree.move_down(1),
            key!(Up) | ctrl!('p') => return tree.move_up(1),
            key!(Backspace) | ctrl!('h') if query.is_empty() => {
                tree.clear_filter();
                self.stop_typing();
                return;
            }
            key!(Backspace) | ctrl!('h') => {
                query.pop();
            }
            ctrl!('w') => {
                let kept = query.trim_end().rfind(char::is_whitespace);
                query.truncate(kept.map_or(0, |index| index + 1));
            }
            ctrl!('u') => query.clear(),
            KeyEvent {
                code: KeyCode::Char(c),
                modifiers,
            } if modifiers.is_empty() => query.push(c),
            _ => return,
        }
        tree.set_filter(&query);
    }

    /// Returns whether the text is not for the document.
    pub fn handle_paste(&mut self, text: &str, editor: &Editor) -> bool {
        if self.focus != Focus::Tree {
            return false;
        }
        if self.is_typing
            && let Some(tree) = &mut self.tree
        {
            let line = text.lines().next().unwrap_or_default();
            let query = tree.filter().unwrap_or_default().to_owned() + line;
            tree.set_filter(&query);
            self.request_folders(editor);
        }
        true
    }

    fn open_file(&mut self, editor: &mut Editor, action: Action) {
        let Some(row) = self.tree.as_ref().map(FileTree::selected_row) else {
            return;
        };
        if row.is_folder {
            return;
        }
        match editor.open(&row.path, action) {
            Ok(_) => self.unfocus(),
            Err(err) => {
                editor.set_error(format!("Could not open {}: {err}", row.path.display()));
            }
        }
    }

    fn current_width(&self, editor: &Editor) -> u16 {
        match position(editor) {
            FileTreePosition::Floating => self.floating_width,
            FileTreePosition::Left | FileTreePosition::Right => self.width,
        }
    }

    fn set_width(&mut self, width: u16, editor: &mut Editor) {
        let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        if position(editor) == FileTreePosition::Floating {
            self.floating_width = floating_area(editor.tree.area(), width)
                .width
                .max(MIN_WIDTH);
            return;
        }
        self.width = width;
        self.make_room(editor);
        if let Some(area) = editor.tree.sidebar_area() {
            // Otherwise making it narrower again would do nothing at first.
            self.width = area.width.max(MIN_WIDTH);
            self.make_room(editor);
        }
    }

    /// Returns whether the event was about the tree.
    pub fn handle_mouse(&mut self, event: &MouseEvent, cx: &mut Context) -> bool {
        let MouseEvent {
            kind, column, row, ..
        } = *event;
        match kind {
            MouseEventKind::Drag(MouseButton::Left) if self.pressed.is_some() => {
                if self.pressed == Some(Pressed::Border)
                    && let Some(area) = cx.editor.tree.sidebar_area()
                {
                    let width = match cx.editor.tree.sidebar_side() {
                        Side::Left => column.saturating_sub(area.x) + 1,
                        Side::Right => area.right().saturating_sub(column),
                    };
                    self.set_width(width, cx.editor);
                }
                return true;
            }
            MouseEventKind::Up(MouseButton::Left) if self.pressed.is_some() => {
                self.pressed = None;
                return true;
            }
            _ => (),
        }

        let is_inside = |area: Rect| {
            (area.left()..area.right()).contains(&column)
                && (area.top()..area.bottom()).contains(&row)
        };
        if !self.area(cx.editor).is_some_and(is_inside) {
            if matches!(kind, MouseEventKind::Down(_)) {
                self.unfocus();
            }
            return false;
        }
        let content_area = self.content_area(cx.editor);
        let rows_area = self.rows_area(cx.editor);
        let Some(tree) = &mut self.tree else {
            return false;
        };
        let scroll_lines = cx.editor.config().scroll_lines.unsigned_abs();
        match kind {
            MouseEventKind::Down(MouseButton::Left) if !is_inside(content_area) => {
                self.pressed = Some(Pressed::Border);
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.pressed = Some(Pressed::Inside);
                let index = self.scroll + usize::from(row.saturating_sub(rows_area.y));
                let is_row = is_inside(rows_area) && index < tree.rows().len();
                if is_row {
                    tree.select(index);
                }
                let is_folder = tree.selected_row().is_folder;
                if is_row && is_folder {
                    tree.toggle_selected();
                }
                self.is_typing = false;
                self.focus(cx.editor);
                if is_row && !is_folder {
                    self.open_file(cx.editor, Action::Replace);
                }
            }
            MouseEventKind::ScrollDown => {
                let last = tree.rows().len().saturating_sub(rows_area.height.into());
                self.scroll = (self.scroll + scroll_lines).min(last);
                self.select_visible(rows_area.height.into());
            }
            MouseEventKind::ScrollUp => {
                self.scroll = self.scroll.saturating_sub(scroll_lines);
                self.select_visible(rows_area.height.into());
            }
            _ => (),
        }
        self.request_folders(cx.editor);
        true
    }

    /// Moves the selection to the closest row on the screen, if it was scrolled out of it.
    fn select_visible(&mut self, height: usize) {
        if let Some(tree) = &mut self.tree {
            let last = self.scroll + height.saturating_sub(1);
            let index = tree.selected().clamp(self.scroll, last);
            if index != tree.selected() {
                tree.select(index);
            }
        }
    }
}

/// The middle of `area`, with some of the text still visible around it.
fn floating_area(area: Rect, width: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(4));
    let height = area.height - area.height / 5;
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

/// Whether the editor handles `key` even while the tree has the focus: the space menu, command
/// mode and the command for the tree itself.
fn is_for_editor(key: KeyEvent, keymaps: &Keymaps) -> bool {
    let map = keymaps.map();
    let Some(binding) = map.get(&Mode::Normal).and_then(|map| map.search(&[key])) else {
        return false;
    };
    match binding {
        KeyTrie::Node(_) => key == key!(' '),
        KeyTrie::MappableCommand(MappableCommand::Static { name, .. }) => {
            matches!(*name, "command_mode" | "file_tree")
        }
        _ => false,
    }
}
