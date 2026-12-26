//! The frame of floating windows such as the command line and the file tree.

use nelix_view::{
    Theme,
    graphics::{Modifier, Rect, Style},
};
use tui::{
    buffer::Buffer as Surface,
    text::{Span, Spans},
    widgets::{Block, BorderType, Widget},
};

/// Style of the frame, and of what should stand out in it. It has no background of its own.
pub(super) fn accent(theme: &Theme) -> Style {
    Style {
        bg: None,
        ..theme.get("ui.text.focus")
    }
}

/// Clears `area` and draws a frame around it. Returns the area inside.
pub(super) fn draw(
    area: Rect,
    title: &str,
    background: Style,
    surface: &mut Surface,
    theme: &Theme,
) -> Rect {
    surface.clear_with(area, background);
    let accent = accent(theme);
    let title = Spans::from(vec![
        Span::styled("─", accent),
        Span::styled(format!(" {title} "), accent.add_modifier(Modifier::BOLD)),
    ]);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(title);
    let inner = block.inner(area);
    block.render(area, surface);
    inner
}

/// Draws a line across the frame of `area`.
pub(super) fn draw_separator(area: Rect, y: u16, surface: &mut Surface, theme: &Theme) {
    if area.width < 2 || !(area.top()..area.bottom()).contains(&y) {
        return;
    }
    let line = format!("├{}┤", "─".repeat(usize::from(area.width) - 2));
    surface.set_stringn(area.x, y, &line, area.width.into(), accent(theme));
}
