use nelix_core::{Position, RopeSlice, doc_formatter::FormattedGrapheme, folding::ClosedFolds};
use nelix_view::{Theme, theme::Style};

use crate::ui::{
    document::{LinePos, TextRenderer},
    text_decorations::Decoration,
};

/// Says how many lines a closed fold hides, after its header.
pub struct FoldSummaries<'a> {
    text: RopeSlice<'a>,
    folds: &'a ClosedFolds,
    style: Style,
    /// The lines hidden below the visual line that is being drawn.
    hidden_lines: Option<usize>,
}

impl<'a> FoldSummaries<'a> {
    pub fn new(text: RopeSlice<'a>, folds: &'a ClosedFolds, theme: &Theme) -> Self {
        Self {
            text,
            folds,
            style: theme
                .try_get("ui.virtual.fold")
                .unwrap_or_else(|| theme.get("ui.linenr")),
            hidden_lines: None,
        }
    }
}

impl Decoration for FoldSummaries<'_> {
    fn reset_pos(&mut self, pos: usize) -> usize {
        self.folds.next_header_end(pos).unwrap_or(usize::MAX)
    }

    fn decorate_grapheme(
        &mut self,
        _renderer: &mut TextRenderer,
        grapheme: &FormattedGrapheme,
    ) -> usize {
        let line = self.text.char_to_line(grapheme.char_idx);
        self.hidden_lines = Some(self.folds.hidden_lines_below(self.text, line));
        self.reset_pos(grapheme.char_idx + 1)
    }

    fn render_virt_lines(
        &mut self,
        renderer: &mut TextRenderer,
        pos: LinePos,
        virt_off: Position,
    ) -> Position {
        let Some(hidden_lines) = self.hidden_lines.take() else {
            return Position::new(0, 0);
        };
        let summary = match hidden_lines {
            1 => "… 1 line".to_string(),
            lines => format!("… {lines} lines"),
        };
        // A blank column after the text leaves room for the cursor.
        let width = 1 + summary.chars().count();
        let viewport = renderer.viewport;
        // The end of the line can be scrolled out of view.
        if let Some(col) = (virt_off.col + 1).checked_sub(renderer.offset.col)
            && col < viewport.width as usize
        {
            renderer.set_stringn(
                viewport.x + col as u16,
                pos.visual_line,
                &summary,
                viewport.width as usize - col,
                self.style,
            );
        }
        Position::new(0, width)
    }
}
