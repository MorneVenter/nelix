//! The popup that tells which commit a line comes from.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use nelix_vcs::{Commit, FileVersion};
use nelix_view::{
    Theme,
    graphics::{Modifier, Rect},
    input::Event,
};
use tui::{
    buffer::Buffer as Surface,
    text::{Span, Spans, Text},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::{
    compositor::{Callback, Component, Context, EventResult},
    key,
    ui::{Popup, text::required_size},
};

pub struct Blame {
    state: State,
    /// Tells the search to stop once the popup is closed.
    is_canceled: Arc<AtomicBool>,
}

enum State {
    Loading,
    Found {
        text: Text<'static>,
        open: Option<Callback>,
    },
    Failed(String),
}

impl Blame {
    pub const ID: &'static str = "blame";

    pub fn popup(is_canceled: Arc<AtomicBool>) -> Popup<Self> {
        let state = State::Loading;
        let contents = Self { state, is_canceled };
        Popup::new(Self::ID, contents).auto_close(true)
    }

    /// Whether this popup waits for the search that `is_canceled` belongs to.
    pub fn is_for(&self, is_canceled: &Arc<AtomicBool>) -> bool {
        Arc::ptr_eq(&self.is_canceled, is_canceled)
    }

    /// Shows what was found. `open` shows what the commit changed.
    pub fn finish(
        &mut self,
        result: anyhow::Result<FileVersion>,
        theme: &Theme,
        open: impl FnOnce(FileVersion) -> Callback,
    ) {
        self.state = match result {
            Ok(version) => State::Found {
                text: describe(&version.commit, theme),
                open: Some(open(version)),
            },
            Err(err) => State::Failed(err.to_string()),
        };
    }

    fn text(&self) -> Text<'_> {
        match &self.state {
            State::Loading => Text::from("Looking for the commit…"),
            State::Failed(message) => Text::from(message.as_str()),
            State::Found { text, .. } => text.clone(),
        }
    }
}

fn describe(commit: &Commit, theme: &Theme) -> Text<'static> {
    let Commit {
        short_id,
        author,
        date,
        title,
        body,
        ..
    } = commit;
    let bold = theme.get("ui.text.focus").add_modifier(Modifier::BOLD);
    let dimmed = theme.get("ui.text.inactive");
    let mut lines = vec![
        Spans::from(Span::styled(title.clone(), bold)),
        Spans::from(format!("{author}, {date}, {short_id}")),
        Spans::default(),
    ];
    if !body.is_empty() {
        // Messages can contain control characters.
        let clean = |line: &str| line.replace('\t', "    ").replace(char::is_control, "");
        lines.extend(body.lines().map(|line| Spans::from(clean(line))));
        lines.push(Spans::default());
    }
    let hint = "Enter shows what it changed in this file";
    lines.push(Spans::from(Span::styled(hint, dimmed)));
    Text::from(lines)
}

impl Drop for Blame {
    fn drop(&mut self) {
        self.is_canceled.store(true, Ordering::Relaxed);
    }
}

impl Component for Blame {
    fn handle_event(&mut self, event: &Event, _cx: &mut Context) -> EventResult {
        if let Event::Key(key!(Enter)) = event
            && let State::Found { open, .. } = &mut self.state
            && let Some(open) = open.take()
        {
            return EventResult::Consumed(Some(Box::new(move |compositor, cx| {
                compositor.remove(Self::ID);
                open(compositor, cx);
            })));
        }
        EventResult::Ignored(None)
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        let text = self.text();
        let area = area.clip_left(1).clip_right(1);
        let scroll = cx.scroll.unwrap_or_default() as u16;
        Paragraph::new(&text)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0))
            .render(area, surface);
    }

    fn required_size(&mut self, viewport: (u16, u16)) -> Option<(u16, u16)> {
        let (width, height) = required_size(&self.text(), viewport.0.saturating_sub(2).max(1));
        Some((width + 2, height))
    }
}
