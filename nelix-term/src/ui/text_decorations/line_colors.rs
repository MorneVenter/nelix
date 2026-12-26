use std::ops::Range;

use nelix_core::syntax::Highlight;
use nelix_view::{
    Theme,
    graphics::{Rect, Style},
};

use super::Decoration;
use crate::ui::document::{LinePos, TextRenderer};

/// Colors lines over the whole width of a view. The text itself needs an overlay with the same
/// highlights, because it can have colors of its own.
pub struct LineColors {
    /// In the order of the lines.
    lines: Vec<(Style, Range<usize>)>,
    area: Rect,
}

impl LineColors {
    pub fn new(lines: Vec<(Highlight, Range<usize>)>, theme: &Theme, area: Rect) -> Self {
        let style = |highlight| {
            // Reversing the empty part of a line would look like text.
            let bg = theme.highlight(highlight).bg;
            Style {
                bg,
                ..Style::default()
            }
        };
        let lines = lines.into_iter().map(|(it, lines)| (style(it), lines));
        Self {
            lines: lines.collect(),
            area,
        }
    }
}

impl Decoration for LineColors {
    fn decorate_line(&mut self, renderer: &mut TextRenderer, pos: LinePos) {
        let next = self
            .lines
            .partition_point(|(_, lines)| lines.end <= pos.doc_line);
        if let Some((style, lines)) = self.lines.get(next)
            && lines.contains(&pos.doc_line)
        {
            let line = Rect::new(self.area.x, pos.visual_line, self.area.width, 1);
            renderer.set_style(line, *style);
        }
    }
}
