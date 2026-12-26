//! The line at the top with the open files.

use std::ops::Range;

use nelix_core::unicode::{segmentation::UnicodeSegmentation, width::UnicodeWidthStr};
use nelix_view::{DocumentId, Editor, document::SCRATCH_BUFFER_NAME, graphics::Rect};
use tui::buffer::Buffer as Surface;

/// Remembers what is where, for the mouse.
#[derive(Default)]
pub(super) struct BufferLine {
    area: Rect,
    /// How many columns are left out before the first one that shows.
    scroll: usize,
    /// The columns of each name, before scrolling.
    names: Vec<(Range<usize>, DocumentId)>,
}

impl BufferLine {
    /// Without this the last place of the line would still react to the mouse.
    pub(super) fn hide(&mut self) {
        self.area = Rect::default();
    }

    pub(super) fn contains(&self, column: u16, row: u16) -> bool {
        (self.area.left()..self.area.right()).contains(&column)
            && (self.area.top()..self.area.bottom()).contains(&row)
    }

    pub(super) fn document_at(&self, column: u16) -> Option<DocumentId> {
        let column = usize::from(column.checked_sub(self.area.x)?) + self.scroll;
        let (_, id) = self
            .names
            .iter()
            .find(|(columns, _)| columns.contains(&column))?;
        Some(*id)
    }

    pub(super) fn render(&mut self, editor: &Editor, area: Rect, surface: &mut Surface) {
        let theme = &editor.theme;
        let background = theme
            .try_get("ui.bufferline.background")
            .unwrap_or_else(|| theme.get("ui.statusline"));
        let active = theme
            .try_get("ui.bufferline.active")
            .unwrap_or_else(|| theme.get("ui.statusline.active"));
        let inactive = theme
            .try_get("ui.bufferline")
            .unwrap_or_else(|| theme.get("ui.statusline.inactive"));
        surface.clear_with(area, background);
        self.area = area;
        self.names.clear();

        let current = view!(editor).doc;
        let mut texts = Vec::new();
        let mut end = 0;
        let mut current_columns = 0..0;
        for doc in editor.documents() {
            let name = doc.path().and_then(|path| path.file_name());
            let name = name.map_or_else(
                || doc.title().unwrap_or(SCRATCH_BUFFER_NAME).into(),
                |name| name.to_string_lossy(),
            );
            let text = format!(" {name}{} ", doc.disk_mark());
            let columns = end..end + text.width();
            end = columns.end;
            if doc.id() == current {
                current_columns = columns.clone();
            }
            self.names.push((columns, doc.id()));
            texts.push(text);
        }

        let width = usize::from(area.width);
        self.scroll = scroll_to(self.scroll, &current_columns, width, end);
        let shown = self.scroll..self.scroll + width;
        for ((columns, id), text) in self.names.iter().zip(&texts) {
            let style = if *id == current { active } else { inactive };
            let mut column = columns.start;
            for grapheme in text.graphemes(true) {
                let end = column + grapheme.width();
                if column >= shown.start && end <= shown.end {
                    let x = area.x + (column - shown.start) as u16;
                    surface.set_stringn(x, area.y, grapheme, end - column, style);
                }
                column = end;
            }
        }
        // In place of the space around a name, or of a part of one that is cut off.
        if shown.start > 0 {
            surface.set_stringn(area.x, area.y, "‹", 1, inactive);
        }
        if shown.end < end && width > 1 {
            surface.set_stringn(area.right() - 1, area.y, "›", 1, inactive);
        }
    }
}

/// The first column to show so that `current` is visible, preferably still `scroll`.
fn scroll_to(scroll: usize, current: &Range<usize>, width: usize, end: usize) -> usize {
    let last = current.start.min(end.saturating_sub(width));
    let first = current.end.saturating_sub(width).min(last);
    scroll.clamp(first, last)
}

#[cfg(test)]
mod test {
    use super::scroll_to;

    #[test]
    fn scrolls_only_as_far_as_needed() {
        assert_eq!(scroll_to(0, &(10..20), 30, 100), 0);
        assert_eq!(scroll_to(0, &(35..45), 30, 100), 15);
        assert_eq!(scroll_to(50, &(35..45), 30, 100), 35);
        // Nothing is left empty after the last name.
        assert_eq!(scroll_to(90, &(95..100), 30, 100), 70);
        assert_eq!(scroll_to(20, &(0..5), 30, 25), 0);
        // A name that is wider than the line shows its start.
        assert_eq!(scroll_to(0, &(10..60), 30, 100), 10);
        assert_eq!(scroll_to(0, &(0..5), 0, 5), 0);
    }
}
