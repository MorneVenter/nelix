//! Draws the file tree.

use std::{collections::HashMap, path::Path};

use nelix_core::{Position, unicode::width::UnicodeWidthStr};
use nelix_view::{
    Editor, Theme,
    document::Mode,
    editor::FileTreePosition,
    file_tree::{FileTree, Row, git::Kind},
    graphics::{CursorKind, Margin, Modifier, Rect, Style},
    info::Info,
};
use tui::buffer::Buffer as Surface;

use super::{FileTreePanel, position};
use crate::{
    compositor::{Component, Compositor, Context, Event, EventResult},
    ui::{frame, icons},
};

impl FileTreePanel {
    /// What is inside the border.
    pub(super) fn content_area(&self, editor: &Editor) -> Rect {
        let area = self.area(editor).unwrap_or_default();
        match position(editor) {
            FileTreePosition::Left => area.clip_right(1),
            FileTreePosition::Right => area.clip_left(1),
            FileTreePosition::Floating => area.inner(Margin::all(1)),
        }
    }

    /// The rows are above the status line.
    pub(super) fn rows_area(&self, editor: &Editor) -> Rect {
        self.content_area(editor).clip_bottom(1)
    }

    fn status_area(&self, editor: &Editor) -> Rect {
        let area = self.content_area(editor);
        area.clip_top(area.height.saturating_sub(1))
    }

    pub fn render(&mut self, surface: &mut Surface, editor: &Editor) {
        let Some(area) = self.area(editor) else {
            return;
        };
        let theme = &editor.theme;
        let background = theme.get("ui.background");
        let position = position(editor);
        if position == FileTreePosition::Floating {
            frame::draw(area, "Files", background, surface, theme);
        } else {
            surface.clear_with(area, background);
            let border = theme.get("ui.window");
            let column = match position {
                FileTreePosition::Right => area.x,
                _ => area.right().saturating_sub(1),
            };
            for y in area.top()..area.bottom() {
                surface.set_stringn(column, y, "│", 1, border);
            }
        }
        self.render_status(self.status_area(editor), surface, theme);

        let rows_area = self.rows_area(editor);
        let height = usize::from(rows_area.height);
        let Some(tree) = &self.tree else {
            return;
        };
        if height == 0 || rows_area.width == 0 {
            return;
        }
        self.scroll = scroll_to(self.scroll, tree.selected(), height, tree.rows().len());

        let open_files: HashMap<&Path, &str> = editor
            .documents()
            .filter_map(|doc| Some((doc.path()?, doc.disk_mark())))
            .collect();
        let rows = tree.rows().iter().enumerate();
        for (y, (index, row)) in (rows_area.y..).zip(rows.skip(self.scroll).take(height)) {
            let line = Rect::new(rows_area.x, y, rows_area.width, 1);
            if index == tree.selected() {
                surface.set_style(line, self.selection_style(theme));
            }
            let open_file = open_files.get(row.path.as_path()).copied();
            self.render_row(tree, row, line, surface, editor, open_file);
        }
    }

    fn selection_style(&self, theme: &Theme) -> Style {
        if self.is_focused() {
            theme.get("ui.menu.selected")
        } else {
            theme
                .try_get("ui.cursorline.primary")
                .unwrap_or_else(|| theme.get("ui.selection"))
        }
    }

    /// `open_file` is the mark of the document if the file is open.
    fn render_row(
        &self,
        tree: &FileTree,
        row: &Row,
        area: Rect,
        surface: &mut Surface,
        editor: &Editor,
        open_file: Option<&str>,
    ) {
        let theme = &editor.theme;
        let change = self.changes.get(&row.path).map(|change| {
            let (mark, scope) = match change.kind {
                Kind::New => ("+", "diff.plus"),
                Kind::Modified => ("~", "diff.delta"),
                Kind::Renamed => (">", "diff.delta.moved"),
                Kind::Deleted => ("-", "diff.minus"),
                Kind::Conflict => ("x", "diff.delta.conflict"),
            };
            let mark = if change.is_staged { "✓" } else { mark };
            (mark, theme.get(scope))
        });
        let mut style = match (row.is_link, row.is_folder) {
            (true, _) => theme.get("ui.text.symlink"),
            (false, true) => theme.get("ui.text.directory"),
            (false, false) => theme.get("ui.text"),
        };
        if row.is_dimmed {
            style = theme.get("ui.text.inactive");
            if theme.try_get_exact("ui.text.inactive").is_none() {
                style = style.add_modifier(Modifier::DIM);
            }
        } else if let Some((_, change_style)) = change {
            style = style.patch(change_style);
        }
        if open_file.is_some() || row.depth == 0 {
            style = style.add_modifier(Modifier::BOLD);
        }
        if let Some(clipboard) = &self.clipboard
            && clipboard.is_cut
            && clipboard.paths.contains(&row.path)
        {
            style = style.add_modifier(Modifier::ITALIC | Modifier::DIM);
        }
        // The background is that of the line.
        style.bg = None;

        if tree.marked().contains(&row.path) {
            let style = theme.get("ui.text.focus").add_modifier(Modifier::BOLD);
            surface.set_stringn(area.x, area.y, "*", 1, Style { bg: None, ..style });
        }
        // The right column is for what git says.
        if let Some((mark, change_style)) = change {
            let style = Style {
                bg: None,
                ..change_style
            };
            surface.set_stringn(area.right() - 1, area.y, mark, 1, style);
        }

        let name = row.path.file_name().unwrap_or(row.path.as_os_str());
        let name = name.to_string_lossy();
        let indent = 2 * row.depth.saturating_sub(1);
        // Names can contain line breaks and other control characters.
        let name = name.replace(char::is_control, "\u{fffd}");
        let mut text = " ".repeat(indent);
        let icon_start = text.len();
        let mut icon_style = style;
        if editor.config().nerd_fonts.is_enabled() {
            let icon = match row.is_folder {
                true => icons::folder(row.is_open),
                false => icons::file(&name),
            };
            if !row.is_dimmed {
                icon_style.fg = theme.get(icon.scope).fg.or(style.fg);
            }
            text.push_str(icon.glyph);
            text.push(' ');
        } else {
            text.push_str(match (row.is_folder, row.is_open) {
                (true, true) => "▾ ",
                (true, false) => "▸ ",
                (false, _) => "  ",
            });
        }
        let name_start = text.len();
        text.push_str(&name);
        let mark = open_file.unwrap_or_default();
        let mark_width = match mark.width() {
            0 => 0,
            width => width + 1,
        };
        // One column for the mark and two for what git says.
        let room = usize::from(area.width).saturating_sub(3);
        let (end, _) = surface.set_string_truncated(
            area.x + 1,
            area.y,
            &text,
            room.saturating_sub(mark_width),
            |offset| match (icon_start..name_start).contains(&offset) {
                true => icon_style,
                false => style,
            },
            true,
            false,
        );
        if mark_width > 0 && room > mark_width {
            surface.set_stringn(end + 1, area.y, mark, mark.width(), style);
        }
    }

    /// Like the status line of a view, and like that it shows which side has the focus.
    fn render_status(&self, line: Rect, surface: &mut Surface, theme: &Theme) {
        let style = if self.is_focused() {
            theme.get("ui.statusline")
        } else {
            theme.get("ui.statusline.inactive")
        };
        if line.area() == 0 {
            return;
        }
        surface.clear_with(line, style);
        surface.set_stringn(line.x, line.y, &self.status(), line.width.into(), style);
    }

    fn status(&self) -> String {
        let Some(tree) = &self.tree else {
            return String::new();
        };
        if let Some(query) = tree.filter() {
            return format!(" /{query}");
        }
        let mut parts = Vec::new();
        if !tree.marked().is_empty() {
            parts.push(format!("{} marked", tree.marked().len()));
        }
        if let Some(clipboard) = &self.clipboard {
            let action = if clipboard.is_cut { "cut" } else { "copied" };
            parts.push(format!("{} {action}", clipboard.paths.len()));
        }
        if parts.is_empty() {
            parts.push(
                if self.is_focused() {
                    "? for keys"
                } else {
                    "Files"
                }
                .to_owned(),
            );
        }
        format!(" {}", parts.join(", "))
    }

    /// The cursor is only visible in the filter.
    pub fn cursor(&self, editor: &Editor) -> (Option<Position>, CursorKind) {
        let area = self.status_area(editor);
        if !self.is_typing || area.area() == 0 {
            return (None, CursorKind::Hidden);
        }
        let column = self.status().width().min(usize::from(area.width) - 1);
        let position = Position::new(area.y.into(), usize::from(area.x) + column);
        let kind = editor.config().cursor_shape.from_mode(Mode::Insert);
        (Some(position), kind)
    }
}

/// The first row to show so that the selected one is visible, preferably still `scroll`.
fn scroll_to(scroll: usize, selected: usize, height: usize, rows: usize) -> usize {
    let first = (selected + 1).saturating_sub(height);
    let last = selected.min(rows.saturating_sub(height));
    scroll.clamp(first.min(last), last)
}

/// Lists the keys of the tree until another key is pressed.
pub(super) struct KeyHelp(Info);

impl KeyHelp {
    pub(super) fn new(editor: &Editor) -> Self {
        let mut keys = vec![
            ("j k", "Down, up"),
            ("h l", "Close or go out, open"),
            ("o, Enter", "Open, or open and close a folder"),
            ("s S", "Open in horizontal, vertical split"),
            ("P", "Go to the folder around it"),
            ("W E", "Close all folders, open all in this one"),
            ("g g, G", "First, last item"),
            ("] g, [ g", "Next, previous file changed in git"),
            ("/", "Filter"),
            (".", "Show or hide hidden and ignored files"),
            ("a", "Create a file, or a folder with / at the end"),
            ("r", "Rename or move"),
            ("v", "Mark or unmark"),
            ("c x p", "Copy, cut, paste here (y copies too)"),
            ("d D", "Move to trash, delete permanently"),
            ("Y", "Copy path to clipboard"),
            ("< >", "Narrower, wider"),
            ("q", "Close the file tree"),
            ("Esc", "Return to the editor"),
        ];
        if !editor.config().nerd_fonts.is_enabled() {
            keys.push(("", "For icons: :set nerd-fonts always"));
        }
        Self(Info::new("File tree", &keys))
    }
}

impl Component for KeyHelp {
    fn handle_event(&mut self, event: &Event, _cx: &mut Context) -> EventResult {
        match event {
            Event::Key(_) | Event::Mouse(_) | Event::Paste(_) => {
                EventResult::Consumed(Some(Box::new(|compositor: &mut Compositor, _| {
                    compositor.pop();
                })))
            }
            _ => EventResult::Ignored(None),
        }
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        self.0.render(area, surface, cx);
    }
}

#[cfg(test)]
mod test {
    use super::scroll_to;

    #[test]
    fn scrolls_only_as_far_as_needed() {
        assert_eq!(scroll_to(0, 3, 5, 20), 0);
        assert_eq!(scroll_to(0, 5, 5, 20), 1);
        assert_eq!(scroll_to(8, 5, 5, 20), 5);
        assert_eq!(scroll_to(3, 5, 5, 20), 3);
        // Nothing is left empty after the last row.
        assert_eq!(scroll_to(18, 19, 5, 20), 15);
        assert_eq!(scroll_to(4, 2, 5, 3), 0);
        assert_eq!(scroll_to(4, 0, 1, 1), 0);
    }
}
