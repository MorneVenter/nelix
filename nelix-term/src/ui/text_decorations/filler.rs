use nelix_core::{
    Position, RopeSlice, doc_formatter::FormattedGrapheme, graphemes::prev_grapheme_boundary,
    side_by_side::Filler,
};
use nelix_view::{
    Theme,
    graphics::{Rect, Style},
};

use super::Decoration;
use crate::ui::document::{LinePos, TextRenderer};

/// Draws the blank rows that line up two sides of a diff, so that they don't look like empty lines.
pub struct FillerPattern<'a> {
    text: RopeSlice<'a>,
    filler: &'a Filler,
    style: Style,
    /// The rows below the visual line that is being drawn.
    rows: usize,
}

impl<'a> FillerPattern<'a> {
    pub fn new(text: RopeSlice<'a>, filler: &'a Filler, theme: &Theme) -> Self {
        Self {
            text,
            filler,
            style: theme
                .try_get_exact("ui.virtual.filler")
                .unwrap_or_else(|| theme.get("ui.virtual.whitespace")),
            rows: 0,
        }
    }

    fn draw(&self, renderer: &mut TextRenderer, first: usize, count: usize) {
        let viewport = renderer.viewport;
        let end = renderer.offset.row + usize::from(viewport.height);
        let pattern = "╱".repeat(usize::from(viewport.width));
        for row in first.max(renderer.offset.row)..(first + count).min(end) {
            // Whatever is drawn for the whole line ends where the filler starts.
            let area = Rect::new(viewport.x, row as u16, viewport.width, 1);
            renderer.set_style(area, self.style);
            renderer.set_string(viewport.x, row as u16, &pattern, self.style);
        }
    }
}

impl Decoration for FillerPattern<'_> {
    fn decorate_line(&mut self, renderer: &mut TextRenderer, pos: LinePos) {
        if pos.doc_line == 0 && pos.first_visual_line {
            let line = usize::from(pos.visual_line);
            self.draw(
                renderer,
                line - self.filler.above.min(line),
                self.filler.above,
            );
        }
    }

    fn reset_pos(&mut self, pos: usize) -> usize {
        // The line ending is the last thing that is drawn before the rows.
        let next = self.filler.next_after(pos + 1);
        next.map_or(usize::MAX, |start| {
            prev_grapheme_boundary(self.text, start.min(self.text.len_chars()))
        })
    }

    fn decorate_grapheme(
        &mut self,
        _renderer: &mut TextRenderer,
        grapheme: &FormattedGrapheme,
    ) -> usize {
        let next_line = grapheme.char_idx + grapheme.doc_chars();
        self.rows = self.filler.rows_before(next_line);
        self.reset_pos(next_line)
    }

    fn render_virt_lines(
        &mut self,
        renderer: &mut TextRenderer,
        pos: LinePos,
        virt_off: Position,
    ) -> Position {
        let rows = std::mem::take(&mut self.rows);
        self.draw(renderer, usize::from(pos.visual_line) + virt_off.row, rows);
        Position::new(rows, 0)
    }
}
