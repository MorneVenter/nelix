//! Draws the settings menu.

use nelix_core::unicode::width::UnicodeWidthStr as _;
use nelix_view::{
    Theme,
    graphics::{Margin, Rect},
};
use tui::{
    buffer::Buffer as Surface,
    text::Text,
    widgets::{Block, Paragraph, Widget as _, Wrap},
};

use super::{
    Purpose, Settings,
    controls::{Control, draw_row},
    files::Scope,
    job_name,
    rows::{self, PAGES, Page, Row, Target},
};
use crate::language_setup::install::{self, State};

const MAX_WIDTH: u16 = 110;
const PAGES_WIDTH: u16 = 16;
/// Below this width there is no room for the list of pages.
const MIN_WIDTH_WITH_PAGES: u16 = 64;
const FORM_WIDTH: u16 = 52;
const HELP_HEIGHT: u16 = 4;

/// Where things were drawn, for the mouse and the cursor.
#[derive(Default)]
pub struct Layout {
    pages: Rect,
    rows: Rect,
    pub cursor: Option<(u16, u16)>,
}

impl Layout {
    pub fn page_at(&self, column: u16, row: u16) -> Option<Page> {
        let line = line_at(self.pages, column, row)?;
        PAGES.get(line).copied()
    }

    /// The visible line of the list.
    pub fn row_at(&self, column: u16, row: u16) -> Option<usize> {
        line_at(self.rows, column, row)
    }
}

fn line_at(area: Rect, column: u16, row: u16) -> Option<usize> {
    let is_inside =
        (area.left()..area.right()).contains(&column) && (area.top()..area.bottom()).contains(&row);
    is_inside.then(|| usize::from(row - area.top()))
}

impl Settings {
    pub(super) fn draw(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        self.layout = Layout::default();
        // The last line has the messages.
        let area = area.clip_bottom(1);
        if self.form.is_some() {
            self.draw_form(area, surface, theme);
        } else {
            self.draw_menu(area, surface, theme);
        }
    }

    /// Draws the control at the side, so that a preview in the editor stays visible.
    fn draw_form(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        let Some(form) = &mut self.form else {
            return;
        };
        let lines = match form.control {
            Control::Input(_) | Control::Capture(_) => 1,
            _ => area.height,
        };
        let height = lines.saturating_add(HELP_HEIGHT + 4).min(area.height);
        let area = area
            .with_width(area.width.min(FORM_WIDTH))
            .with_height(height);
        let inner = draw_box(area, &form.title, surface, theme);
        let (control, help) = split_help(inner, HELP_HEIGHT + 1);
        self.layout.cursor = form.control.render(control, surface, theme);

        let error = match &form.control {
            Control::Input(input) => input.error.as_deref(),
            Control::Entries(entries) => entries.error.as_deref(),
            Control::Capture(capture) => capture.warning.as_deref(),
            _ => None,
        };
        let (text, keys) = form.control.help();
        let text = match (&form.purpose, text) {
            (Purpose::Setting(setting), "") => setting.help,
            (_, text) => text,
        };
        draw_help(
            help,
            error.unwrap_or(text),
            error.is_some(),
            keys,
            surface,
            theme,
        );
    }

    fn draw_menu(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        let width = area.width.min(MAX_WIDTH);
        let height = if area.height < 30 {
            area.height
        } else {
            area.height * 85 / 100
        };
        let area = Rect::new(
            area.x + (area.width - width) / 2,
            area.y + (area.height - height) / 2,
            width,
            height,
        );
        let scope = match self.scope {
            Scope::User => "yours",
            Scope::Workspace => "only this workspace",
        };
        let has_pages = area.width >= MIN_WIDTH_WITH_PAGES;
        let title = match self.page {
            _ if self.search.is_active() => format!("Settings: search ({scope})"),
            page @ (Page::Language(_) | Page::Tools) => {
                format!("Settings: {} ({scope})", page.name())
            }
            page if !has_pages => format!("Settings: {} ({scope})", page.name()),
            _ => format!("Settings ({scope})"),
        };
        let mut inner = draw_box(area, &title, surface, theme);

        if has_pages {
            let pages = inner.with_width(PAGES_WIDTH);
            for (line, page) in PAGES.into_iter().enumerate() {
                let style = theme.get(if self.is_page(page) && !self.search.is_active() {
                    "ui.menu.selected"
                } else {
                    "ui.text"
                });
                draw_row(
                    pages,
                    line as u16,
                    &format!(" {}", page.name()),
                    style,
                    surface,
                );
            }
            self.layout.pages = pages.with_height(pages.height.min(PAGES.len() as u16));
            inner = inner.clip_left(PAGES_WIDTH + 1);
        }

        let (mut list, help) = split_help(inner, HELP_HEIGHT);
        if self.search.is_active() {
            surface.set_stringn(
                list.x,
                list.y,
                "/",
                usize::from(list.width),
                theme.get("ui.text.focus"),
            );
            let input = list.with_height(list.height.min(1));
            let cursor = self
                .search
                .input
                .render(input, surface, theme.get("ui.text"));
            self.layout.cursor = cursor.filter(|_| self.search.is_typing);
            list = list.clip_top(1);
        }
        self.layout.rows = list;
        self.draw_rows(list, surface, theme);

        let keys = self
            .row()
            .map_or("/: search  Esc: close", |row| key_help(&row.target));
        let failure = self
            .row()
            .and_then(job_name)
            .and_then(|name| install::job(&name));
        let failure = failure.and_then(|job| match job.state {
            State::Failed(message) => Some(message),
            State::Running(_) => None,
        });
        let text = self.row().map_or("", |row| row.help.as_str());
        let text = failure.as_deref().unwrap_or(text);
        draw_help(help, text, failure.is_some(), keys, surface, theme);
    }

    fn draw_rows(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        if self.rows.is_empty() {
            let style = theme.get("ui.text.inactive");
            draw_row(area, 0, " Nothing found", style, surface);
        }
        let visible = self.list.visible(area.height, self.rows.len());
        for (line, index) in visible.enumerate() {
            let row = &self.rows[index];
            let is_selected = index == self.list.selected;
            draw_setting(area, line as u16, row, is_selected, surface, theme);
        }
    }
}

fn draw_setting(
    area: Rect,
    line: u16,
    row: &Row,
    is_selected: bool,
    surface: &mut Surface,
    theme: &Theme,
) {
    if row.is_heading() {
        draw_row(area, line, &row.label, theme.get("ui.text.focus"), surface);
        return;
    }
    let style = theme.get(if is_selected {
        "ui.menu.selected"
    } else {
        "ui.text"
    });
    let mark = if row.is_changed { '*' } else { ' ' };
    draw_row(area, line, &format!("{mark}{}", row.label), style, surface);
    let label_width = (area.width / 2).min(40);
    let value_area = area.clip_left(label_width);
    let job = job_name(row).and_then(|name| install::job(&name));
    let has_job = job.is_some();
    let value = job.map_or_else(|| row.value.clone(), |job| job.summary());
    let value = if rows::is_switch(&row.target) && !has_job {
        let mark = if value == "On" { "[x]" } else { "[ ]" };
        format!(" {mark} {value}")
    } else {
        format!(" {value}")
    };
    if !value.trim().is_empty() {
        draw_row(value_area, line, &value, style, surface);
    }
}

fn key_help(target: &Target) -> &'static str {
    match target {
        Target::Heading => "",
        Target::Setting(_) | Target::Theme(_) => {
            "Enter: change  r: reset  w: you or workspace  /: search  o: open file  Esc: close"
        }
        Target::Binding(_) => {
            "Enter: new keys  a: more keys  d: unbind  r: reset  /: search  Esc: close"
        }
        Target::SwitchedOff(_) => "Enter: new keys  r: reset  /: search  Esc: close",
        Target::Unbound(_) | Target::NewCommand => "Enter: bind  /: search  Esc: close",
        Target::Language(_) => "Enter: turn on or change  x: cancel  /: search  Esc: close",
        Target::Part(..) => "Enter: change  o: open file  Esc: back",
        Target::ByHand => "Enter: open the book  o: open file  /: search  Esc: close",
        Target::Tools => "Enter: open  /: search  Esc: close",
        Target::UpdateTools(_) => "Enter: update  x: cancel  Esc: back",
        Target::Tool(_) => {
            "Enter: update or repair  b: earlier version  d: remove  x: cancel  Esc: back"
        }
    }
}

/// Draws a frame and returns the area in it.
fn draw_box(area: Rect, title: &str, surface: &mut Surface, theme: &Theme) -> Rect {
    surface.clear_with(area, theme.get("ui.popup"));
    let block = Block::bordered().title(format!(" {title} "));
    let inner = block.inner(area);
    block.render(area, surface);
    inner.inner(Margin::horizontal(1))
}

/// Leaves some lines at the bottom, unless the rest would be too small to use.
fn split_help(area: Rect, help_height: u16) -> (Rect, Rect) {
    if area.height < help_height + 2 {
        return (area, Rect::default());
    }
    (
        area.clip_bottom(help_height + 1),
        area.clip_top(area.height - help_height),
    )
}

/// The explanation, and the keys on the last lines.
fn draw_help(
    area: Rect,
    text: &str,
    is_error: bool,
    keys: &str,
    surface: &mut Surface,
    theme: &Theme,
) {
    if area.height == 0 {
        return;
    }
    let key_lines = if keys.width() > usize::from(area.width) {
        2
    } else {
        1
    };
    let style = theme.get(if is_error { "error" } else { "ui.text" });
    let (text_area, keys_area) = (
        area.clip_bottom(key_lines),
        area.clip_top(area.height.saturating_sub(key_lines)),
    );
    for (text, style, area) in [
        (text, style, text_area),
        (keys, theme.get("ui.text.inactive"), keys_area),
    ] {
        let text = Text::styled(text.to_owned(), style);
        Paragraph::new(&text)
            .wrap(Wrap { trim: true })
            .render(area, surface);
    }
}
