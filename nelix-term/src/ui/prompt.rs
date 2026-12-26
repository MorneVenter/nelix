use crate::compositor::{Component, Compositor, Context, Event, EventResult};
use crate::{
    alt, ctrl, key, shift,
    ui::{self, frame, icons},
};
use arc_swap::ArcSwap;
use nelix_core::syntax;
use nelix_view::document::Mode;
use nelix_view::input::KeyEvent;
use nelix_view::keyboard::KeyCode;
use std::sync::Arc;
use std::{borrow::Cow, ops::RangeFrom};
use tui::buffer::Buffer as Surface;
use tui::text::Span;
use tui::widgets::{Block, Widget};

use nelix_core::{
    Position,
    unicode::segmentation::{GraphemeCursor, UnicodeSegmentation},
    unicode::width::UnicodeWidthStr,
};
use nelix_view::{
    Editor, Theme,
    editor::CommandLineStyle,
    graphics::{CursorKind, Margin, Modifier, Rect, Style},
};

type PromptCharHandler = Box<dyn Fn(&mut Prompt, char, &Context)>;

/// The text of a completion, and where it starts. It replaces the word up to the cursor and the rest
/// of that word after it.
pub type Completion = (RangeFrom<usize>, Span<'static>);
type CompletionFn = Box<dyn FnMut(&Editor, &str) -> Vec<Completion>>;
type CallbackFn = Box<dyn FnMut(&mut Context, &str, PromptEvent)>;
pub type DocFn = Box<dyn Fn(&str) -> Option<Cow<str>>>;

pub struct Prompt {
    prompt: Cow<'static, str>,
    line: String,
    cursor: usize,
    // Fields used for Component callbacks and rendering:
    line_area: Rect,
    anchor: usize,
    truncate_start: bool,
    truncate_end: bool,
    // ---
    completion: Vec<Completion>,
    /// The line and cursor that the completions are for.
    completed_line: (String, usize),
    selection: Option<usize>,
    history_register: Option<char>,
    history_pos: Option<usize>,
    completion_fn: CompletionFn,
    callback_fn: CallbackFn,
    pub doc_fn: DocFn,
    next_char_handler: Option<PromptCharHandler>,
    language: Option<(&'static str, Arc<ArcSwap<syntax::Loader>>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PromptEvent {
    /// The prompt input has been updated.
    Update,
    /// Validate and finalize the change.
    Validate,
    /// Abort the change, reverting to the initial state.
    Abort,
}

pub enum CompletionDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy)]
pub enum Movement {
    BackwardChar(usize),
    BackwardWord(usize),
    ForwardChar(usize),
    ForwardWord(usize),
    StartOfLine,
    EndOfLine,
    None,
}

/// The byte index of the first grapheme to show of a prompt line, so that the cursor is visible.
/// `anchor` is the previous one. The line can be a different one since then.
fn scroll_line(line: &str, cursor: usize, anchor: usize, width: usize) -> usize {
    if line.width() < width {
        return 0;
    }
    let anchor = line.floor_char_boundary(anchor);
    if cursor <= anchor {
        // Ensure the grapheme before the cursor is in view.
        return line[..cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(idx, _)| idx);
    }
    // The last column shows an ellipsis if there is more text.
    let max_width = if line[cursor..].width() == 0 {
        width
    } else {
        width.saturating_sub(1)
    };
    let mut width = 0;
    line[anchor..cursor]
        .grapheme_indices(true)
        .rev()
        .find_map(|(idx, grapheme)| {
            width += grapheme.width();
            (width > max_width).then_some(anchor + idx + grapheme.len())
        })
        .unwrap_or(anchor)
}

/// Puts a completion that starts at `start` in place of the word at `cursor`. Returns the new line
/// and cursor. The cursor stays inside the quotes of a folder, so that its contents can follow.
fn complete_line(line: &str, cursor: usize, start: usize, completion: &str) -> (String, usize) {
    let is_in_word = |grapheme: &&str| {
        let c = grapheme.chars().next();
        c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
    };
    let after = &line[cursor..];
    let word_end: usize = after
        .graphemes(true)
        .take_while(is_in_word)
        .map(str::len)
        .sum();
    let mut after = &after[word_end..];
    let quoted_folder = completion
        .strip_suffix('\'')
        .filter(|completion| completion.ends_with(std::path::MAIN_SEPARATOR));
    if quoted_folder.is_some() || completion.ends_with(std::path::MAIN_SEPARATOR) {
        after = after
            .strip_prefix(std::path::MAIN_SEPARATOR)
            .unwrap_or(after);
    }
    let before = &line[..start];
    let cursor = before.len() + quoted_folder.unwrap_or(completion).len();
    (format!("{before}{completion}{after}"), cursor)
}

fn is_word_sep(c: char) -> bool {
    c == std::path::MAIN_SEPARATOR || c.is_whitespace()
}

impl Prompt {
    pub fn new(
        prompt: Cow<'static, str>,
        history_register: Option<char>,
        completion_fn: impl FnMut(&Editor, &str) -> Vec<Completion> + 'static,
        callback_fn: impl FnMut(&mut Context, &str, PromptEvent) + 'static,
    ) -> Self {
        Self {
            prompt,
            line: String::new(),
            cursor: 0,
            line_area: Rect::default(),
            anchor: 0,
            truncate_start: false,
            truncate_end: false,
            completion: Vec::new(),
            completed_line: (String::new(), 0),
            selection: None,
            history_register,
            history_pos: None,
            completion_fn: Box::new(completion_fn),
            callback_fn: Box::new(callback_fn),
            doc_fn: Box::new(|_| None),
            next_char_handler: None,
            language: None,
        }
    }

    /// Gets the byte index in the input representing the current cursor location.
    #[inline]
    pub(crate) fn position(&self) -> usize {
        self.cursor
    }

    pub fn with_line(mut self, line: String, editor: &Editor) -> Self {
        self.set_line(line, editor);
        self
    }

    pub fn set_line(&mut self, line: String, editor: &Editor) {
        let cursor = line.len();
        self.line = line;
        self.cursor = cursor;
        self.recalculate_completion(editor);
    }

    pub fn with_language(
        mut self,
        language: &'static str,
        loader: Arc<ArcSwap<syntax::Loader>>,
    ) -> Self {
        self.language = Some((language, loader));
        self
    }

    pub fn line(&self) -> &String {
        &self.line
    }

    pub fn with_history_register(&mut self, history_register: Option<char>) -> &mut Self {
        self.history_register = history_register;
        self
    }

    pub(crate) fn history_register(&self) -> Option<char> {
        self.history_register
    }

    pub(crate) fn first_history_completion<'a>(
        &'a self,
        editor: &'a Editor,
    ) -> Option<Cow<'a, str>> {
        self.history_register
            .and_then(|reg| editor.registers.first(reg, editor))
    }

    pub fn recalculate_completion(&mut self, editor: &Editor) {
        self.exit_selection();
        self.completion = (self.completion_fn)(editor, &self.line[..self.cursor]);
        self.completed_line = (self.line.clone(), self.cursor);
    }

    /// Compute the cursor position after applying movement
    /// Taken from: <https://github.com/wez/wezterm/blob/e0b62d07ca9bf8ce69a61e30a3c20e7abc48ce7e/termwiz/src/lineedit/mod.rs#L516-L611>
    fn eval_movement(&self, movement: Movement) -> usize {
        match movement {
            Movement::BackwardChar(rep) => {
                let mut position = self.cursor;
                for _ in 0..rep {
                    let mut cursor = GraphemeCursor::new(position, self.line.len(), false);
                    if let Ok(Some(pos)) = cursor.prev_boundary(&self.line, 0) {
                        position = pos;
                    } else {
                        break;
                    }
                }
                position
            }
            Movement::BackwardWord(rep) => {
                let char_indices: Vec<(usize, char)> = self.line.char_indices().collect();
                if char_indices.is_empty() {
                    return self.cursor;
                }
                let mut char_position = char_indices
                    .iter()
                    .position(|(idx, _)| *idx == self.cursor)
                    .unwrap_or(char_indices.len() - 1);

                for _ in 0..rep {
                    if char_position == 0 {
                        break;
                    }

                    let mut found = None;
                    for prev in (0..char_position - 1).rev() {
                        if is_word_sep(char_indices[prev].1) {
                            found = Some(prev + 1);
                            break;
                        }
                    }

                    char_position = found.unwrap_or(0);
                }
                char_indices[char_position].0
            }
            Movement::ForwardWord(rep) => {
                let char_indices: Vec<(usize, char)> = self.line.char_indices().collect();
                if char_indices.is_empty() {
                    return self.cursor;
                }
                let mut char_position = char_indices
                    .iter()
                    .position(|(idx, _)| *idx == self.cursor)
                    .unwrap_or(char_indices.len());

                for _ in 0..rep {
                    // Skip any non-whitespace characters
                    while char_position < char_indices.len()
                        && !is_word_sep(char_indices[char_position].1)
                    {
                        char_position += 1;
                    }

                    // Skip any whitespace characters
                    while char_position < char_indices.len()
                        && is_word_sep(char_indices[char_position].1)
                    {
                        char_position += 1;
                    }

                    // We are now on the start of the next word
                }
                char_indices
                    .get(char_position)
                    .map(|(i, _)| *i)
                    .unwrap_or_else(|| self.line.len())
            }
            Movement::ForwardChar(rep) => {
                let mut position = self.cursor;
                for _ in 0..rep {
                    let mut cursor = GraphemeCursor::new(position, self.line.len(), false);
                    if let Ok(Some(pos)) = cursor.next_boundary(&self.line, 0) {
                        position = pos;
                    } else {
                        break;
                    }
                }
                position
            }
            Movement::StartOfLine => 0,
            Movement::EndOfLine => self.line.len(),
            Movement::None => self.cursor,
        }
    }

    pub fn insert_char(&mut self, c: char, cx: &Context) {
        if let Some(handler) = &self.next_char_handler.take() {
            handler(self, c, cx);

            self.next_char_handler = None;
            return;
        }

        self.line.insert(self.cursor, c);
        let mut cursor = GraphemeCursor::new(self.cursor, self.line.len(), false);
        if let Ok(Some(pos)) = cursor.next_boundary(&self.line, 0) {
            self.cursor = pos;
        }
        self.recalculate_completion(cx.editor);
    }

    pub fn insert_str(&mut self, s: &str, editor: &Editor) {
        self.line.insert_str(self.cursor, s);
        self.cursor += s.len();
        self.recalculate_completion(editor);
    }

    pub fn move_cursor(&mut self, movement: Movement, editor: &Editor) {
        let pos = self.eval_movement(movement);
        if pos != self.cursor {
            self.cursor = pos;
            self.recalculate_completion(editor);
        }
    }

    /// Whether the text before the cursor is a folder, so that its contents can be completed.
    fn is_after_separator(&self) -> bool {
        self.line[..self.cursor].ends_with(std::path::MAIN_SEPARATOR)
    }

    pub fn delete_char_backwards(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::BackwardChar(1));
        self.line.replace_range(pos..self.cursor, "");
        self.cursor = pos;

        self.recalculate_completion(editor);
    }

    pub fn delete_char_forwards(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::ForwardChar(1));
        self.line.replace_range(self.cursor..pos, "");

        self.recalculate_completion(editor);
    }

    pub fn delete_word_backwards(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::BackwardWord(1));
        self.line.replace_range(pos..self.cursor, "");
        self.cursor = pos;

        self.recalculate_completion(editor);
    }

    pub fn delete_word_forwards(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::ForwardWord(1));
        self.line.replace_range(self.cursor..pos, "");

        self.recalculate_completion(editor);
    }

    pub fn kill_to_start_of_line(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::StartOfLine);
        self.line.replace_range(pos..self.cursor, "");
        self.cursor = pos;

        self.recalculate_completion(editor);
    }

    pub fn kill_to_end_of_line(&mut self, editor: &Editor) {
        let pos = self.eval_movement(Movement::EndOfLine);
        self.line.replace_range(self.cursor..pos, "");

        self.recalculate_completion(editor);
    }

    pub fn clear(&mut self, editor: &Editor) {
        self.line.clear();
        self.cursor = 0;
        self.recalculate_completion(editor);
    }

    pub fn change_history(
        &mut self,
        cx: &mut Context,
        register: char,
        direction: CompletionDirection,
    ) {
        (self.callback_fn)(cx, &self.line, PromptEvent::Abort);
        let mut values = match cx.editor.registers.read(register, cx.editor) {
            Some(values) if values.len() > 0 => values.rev(),
            _ => return,
        };

        let end = values.len().saturating_sub(1);

        let index = match direction {
            CompletionDirection::Forward => self.history_pos.map_or(0, |i| i + 1),
            CompletionDirection::Backward => self
                .history_pos
                .unwrap_or_else(|| values.len())
                .saturating_sub(1),
        }
        .min(end);

        self.line = values.nth(index).unwrap().to_string();
        // Appease the borrow checker.
        drop(values);

        self.history_pos = Some(index);

        self.cursor = self.line.len();
        (self.callback_fn)(cx, &self.line, PromptEvent::Update);
        self.recalculate_completion(cx.editor);
    }

    pub fn change_completion_selection(&mut self, direction: CompletionDirection) {
        if self.completion.is_empty() {
            return;
        }

        let index = match direction {
            CompletionDirection::Forward => self.selection.map_or(0, |i| i + 1),
            CompletionDirection::Backward => {
                self.selection.unwrap_or(0) + self.completion.len() - 1
            }
        } % self.completion.len();

        self.selection = Some(index);

        let (range, item) = &self.completion[index];

        let (line, cursor) = &self.completed_line;
        (self.line, self.cursor) = complete_line(line, *cursor, range.start, &item.content);
    }

    pub fn exit_selection(&mut self) {
        self.selection = None;
    }
}

const BASE_WIDTH: u16 = 30;

const MAX_COMPLETION_ROWS: u16 = 10;

/// The most columns that a floating prompt takes.
const FLOATING_WIDTH: u16 = 80;

/// In a smaller terminal, the prompt is at the bottom.
const MIN_FLOATING_SIZE: (u16, u16) = (30, 10);

/// The number of columns and rows for completions in an area of this width.
fn completion_grid(completions: &[Completion], width: u16) -> (u16, u16) {
    let max_len = completions
        .iter()
        .map(|(_, completion)| completion.content.len() as u16)
        .max()
        .unwrap_or(BASE_WIDTH)
        .max(BASE_WIDTH);
    let columns = std::cmp::max(1, width / max_len);
    let rows = (completions.len() as u16)
        .div_ceil(columns)
        .min(MAX_COMPLETION_ROWS);
    (columns, rows)
}

/// Where the parts of a floating prompt are. All but `area` are without the frame.
#[derive(Debug, PartialEq, Eq)]
struct FloatingLayout {
    area: Rect,
    line: Rect,
    completions: Rect,
    doc: Rect,
}

impl FloatingLayout {
    /// `rows` and `doc_rows` are the heights that the completions and documentation would like to
    /// have. They get less if there is no room, and are above the line if it is `at_bottom`.
    fn new(viewport: Rect, rows: u16, doc_rows: u16, at_bottom: bool) -> Self {
        let width = viewport.width.saturating_sub(4).min(FLOATING_WIDTH);
        let x = viewport.x + (viewport.width - width) / 2;
        // At the bottom there are the status line and the line for messages.
        let bottom = viewport.bottom().saturating_sub(2);
        let top = match at_bottom {
            true => viewport.y,
            false => viewport.y + viewport.height / 6,
        };

        // The frame and the line take three rows, and the other parts also need a separator.
        let mut room = bottom.saturating_sub(top).saturating_sub(3);
        let mut take = |wanted: u16| {
            let height = wanted.min(room.saturating_sub(1));
            if height > 0 {
                room -= height + 1;
            }
            height
        };
        let rows = take(rows);
        let doc_rows = take(doc_rows);
        let part = |height: u16| if height > 0 { height + 1 } else { 0 };
        let height = 3 + part(rows) + part(doc_rows);

        let y = if at_bottom {
            bottom.saturating_sub(height)
        } else {
            top
        };
        let area = Rect::new(x, y, width, height);
        let inner = area.inner(Margin::all(1));
        let at = |y, height| Rect::new(inner.x, y, inner.width, height);
        if at_bottom {
            let line_y = area.bottom().saturating_sub(2);
            let completions_y = line_y.saturating_sub(part(rows));
            Self {
                area,
                line: at(line_y, 1),
                completions: at(completions_y, rows),
                doc: at(completions_y.saturating_sub(part(doc_rows)), doc_rows),
            }
        } else {
            let completions_y = inner.y + 2;
            Self {
                area,
                line: at(inner.y, 1),
                completions: at(completions_y, rows),
                doc: at(completions_y + part(rows), doc_rows),
            }
        }
    }
}

impl Prompt {
    /// Draws the prompt in the last line of `area`, with completions above it.
    pub fn render_prompt(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        let theme = &cx.editor.theme;
        let prompt_color = theme.get("ui.text");
        let background = theme.get("ui.background");

        let (_, height) = completion_grid(&self.completion, area.width);
        let height = height.min(area.height.saturating_sub(1));
        let completion_area = Rect::new(
            area.x,
            area.height.saturating_sub(height + 1),
            area.width,
            height,
        );
        self.render_completions(completion_area, surface, theme);

        if let Some(doc) = (self.doc_fn)(&self.line) {
            let mut text = ui::Text::new(doc.to_string());

            let max_width = BASE_WIDTH * 3;
            let horizontal_padding = 2; // border + margin
            let vertical_padding = 1; // border only
            let text_width = max_width - horizontal_padding * 2;

            let viewport = area;

            let (_width, height) = ui::text::required_size(&text.contents, text_width);

            let area = viewport.intersection(Rect::new(
                completion_area.x,
                completion_area
                    .y
                    .saturating_sub(height + vertical_padding * 2),
                max_width,
                height + vertical_padding * 2,
            ));

            let background = theme.get("ui.help");
            surface.clear_with(area, background);

            let block = Block::bordered()
                // .title(self.title.as_str())
                .border_style(background);

            let inner = block.inner(area).inner(Margin::horizontal(1));

            block.render(area, surface);
            text.render(inner, surface, cx);
        }

        let line = area.height.saturating_sub(1);
        surface.clear_with(area.clip_top(line), background);
        // render buffer text
        surface.set_string(area.x, area.y + line, &self.prompt, prompt_color);

        let line_area = area
            .clip_left(self.prompt.len() as u16)
            .clip_top(line)
            .clip_right(2);
        self.render_line(line_area, surface, cx.editor);
    }

    /// Draws the prompt in a window over the text.
    fn render_floating(&mut self, viewport: Rect, surface: &mut Surface, cx: &mut Context) {
        const PADDING: u16 = 1;
        let theme = &cx.editor.theme;
        let width = viewport.width.saturating_sub(4).min(FLOATING_WIDTH);
        let inner_width = width.saturating_sub(2 + 2 * PADDING);
        let (_, rows) = completion_grid(&self.completion, inner_width);
        let doc = (self.doc_fn)(&self.line).map(|doc| ui::Text::new(doc.into_owned()));
        let doc_rows = doc.as_ref().map_or(0, |doc| {
            ui::text::required_size(&doc.contents, inner_width).1
        });
        // The text shows what a pattern matches, and scrolling keeps that away from the bottom.
        let layout = FloatingLayout::new(viewport, rows, doc_rows, self.is_pattern());

        let background = theme.get("ui.popup");
        frame::draw(layout.area, &self.title(), background, surface, theme);
        let is_above = |part: Rect| part.y < layout.line.y;
        for part in [layout.completions, layout.doc] {
            if part.height > 0 {
                let y = if is_above(part) {
                    part.bottom()
                } else {
                    part.y - 1
                };
                frame::draw_separator(layout.area, y, surface, theme);
            }
        }

        if layout.completions.height > 0 {
            surface.clear_with(layout.completions, theme.get("ui.menu"));
            let area = layout.completions.inner(Margin::horizontal(PADDING));
            self.render_completions(area, surface, theme);
        }

        let icon = self.icon(cx.editor.config().nerd_fonts.is_enabled());
        let line = layout.line.inner(Margin::horizontal(PADDING));
        let icon_style = frame::accent(theme).add_modifier(Modifier::BOLD);
        surface.set_stringn(line.x, line.y, icon, 1, icon_style);
        // The cursor needs a column after the text.
        self.render_line(line.clip_left(2).clip_right(1), surface, cx.editor);

        if let Some(mut doc) = doc {
            let area = layout.doc.inner(Margin::horizontal(PADDING));
            doc.render(area, surface, cx);
        }
    }

    /// Whether the text changes with what is typed, to show what matches.
    fn is_pattern(&self) -> bool {
        self.language.is_some()
    }

    fn title(&self) -> String {
        let title = self.prompt.trim().trim_end_matches(':');
        let mut chars = title.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => "Command".to_owned(),
        }
    }

    fn icon(&self, has_nerd_font: bool) -> &'static str {
        let (icon, fallback) = match self.history_register {
            Some(':') => (icons::COMMAND, ":"),
            Some('|') => (icons::SHELL, "$"),
            _ if self.is_pattern() => (icons::SEARCH, "/"),
            _ => (icons::INPUT, ">"),
        };
        if has_nerd_font { icon } else { fallback }
    }

    fn render_completions(&self, area: Rect, surface: &mut Surface, theme: &Theme) {
        if area.height == 0 || self.completion.is_empty() {
            return;
        }
        let completion_color = theme.get("ui.menu");
        let selected_color = theme.get("ui.menu.selected");
        let (cols, _) = completion_grid(&self.completion, area.width);
        let col_width = (area.width.saturating_sub(cols)) / cols;
        let items = area.height as usize * cols as usize;

        let offset = self
            .selection
            .map(|selection| selection / items * items)
            .unwrap_or_default();

        surface.clear_with(area, completion_color);

        let mut row = 0;
        let mut col = 0;

        for (i, (_range, completion)) in self.completion.iter().enumerate().skip(offset).take(items)
        {
            let is_selected = Some(i) == self.selection;

            let completion_item_style = if is_selected {
                selected_color
            } else {
                completion_color.patch(completion.style)
            };

            surface.set_stringn(
                area.x + col * (1 + col_width),
                area.y + row,
                &completion.content,
                col_width.saturating_sub(1) as usize,
                completion_item_style,
            );

            row += 1;
            if row > area.height - 1 {
                row = 0;
                col += 1;
            }
        }
    }

    /// Draws what is typed.
    fn render_line(&mut self, area: Rect, surface: &mut Surface, editor: &Editor) {
        let theme = &editor.theme;
        let text_style = theme.get("ui.text");
        let line_width = area.width as usize;
        self.line_area = area;

        self.anchor = scroll_line(&self.line, self.cursor, self.anchor, line_width);
        self.truncate_start = self.anchor > 0;
        self.truncate_end = self.line[self.anchor..].width() > line_width;

        if self.line.is_empty() {
            // Show the most recently entered value as a suggestion.
            if let Some(suggestion) = self.first_history_completion(editor) {
                let style = theme.get("ui.text.inactive");
                surface.set_stringn(area.x, area.y, &suggestion, line_width, style);
            }
            return;
        }

        let styles = self.highlight_line(theme);
        surface.set_string_anchored(
            area.x,
            area.y,
            self.truncate_start,
            self.truncate_end,
            &self.line[self.anchor..],
            line_width,
            |offset| {
                let offset = self.anchor + offset;
                let index = styles.partition_point(|(end, _)| *end <= offset);
                let style = styles.get(index).map(|(_, style)| *style);
                style.map_or(text_style, |style| text_style.patch(style))
            },
        );
    }

    /// The styles of the line if it is in some language, each with the byte where it ends.
    fn highlight_line(&self, theme: &Theme) -> Vec<(usize, Style)> {
        let Some((language, loader)) = &self.language else {
            return Vec::new();
        };
        // Highlighting would change the length of these.
        let line = self.line.replace(['\t', '\n'], " ");
        let loader = loader.load();
        let text =
            ui::markdown::highlighted_code_block(&line, language, Some(theme), &loader, None);
        let mut end = 0;
        text.lines
            .iter()
            .flat_map(|line| &line.0)
            .map(|span| {
                end += span.content.len();
                (end, span.style)
            })
            .collect()
    }
}

impl Component for Prompt {
    fn handle_event(&mut self, event: &Event, cx: &mut Context) -> EventResult {
        let event = match event {
            Event::Paste(data) => {
                self.insert_str(data, cx.editor);
                self.recalculate_completion(cx.editor);
                return EventResult::Consumed(None);
            }
            Event::Key(event) => *event,
            Event::Resize(..) => return EventResult::Consumed(None),
            // Prompt is a modal and should consume mouse events so clicks don't fall
            // through to the editor underneath
            Event::Mouse(_) => return EventResult::Consumed(None),
            _ => return EventResult::Ignored(None),
        };

        let close_fn = EventResult::Consumed(Some(Box::new(|compositor: &mut Compositor, _| {
            // remove the layer
            compositor.pop();
        })));

        match event {
            ctrl!('c') | key!(Esc) => {
                (self.callback_fn)(cx, &self.line, PromptEvent::Abort);
                return close_fn;
            }
            alt!('b') | ctrl!(Left) => self.move_cursor(Movement::BackwardWord(1), cx.editor),
            alt!('f') | ctrl!(Right) => self.move_cursor(Movement::ForwardWord(1), cx.editor),
            ctrl!('b') | key!(Left) => self.move_cursor(Movement::BackwardChar(1), cx.editor),
            ctrl!('f') | key!(Right) => self.move_cursor(Movement::ForwardChar(1), cx.editor),
            ctrl!('e') | key!(End) => self.move_cursor(Movement::EndOfLine, cx.editor),
            ctrl!('a') | key!(Home) => self.move_cursor(Movement::StartOfLine, cx.editor),
            ctrl!('w') | alt!(Backspace) | ctrl!(Backspace) => {
                self.delete_word_backwards(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            alt!('d') | alt!(Delete) | ctrl!(Delete) => {
                self.delete_word_forwards(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            ctrl!('k') => {
                self.kill_to_end_of_line(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            ctrl!('u') => {
                self.kill_to_start_of_line(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            ctrl!('h') | key!(Backspace) | shift!(Backspace) => {
                self.delete_char_backwards(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            ctrl!('d') | key!(Delete) => {
                self.delete_char_forwards(cx.editor);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            ctrl!('s') => {
                let (view, doc) = current!(cx.editor);
                let text = doc.text().slice(..);

                use nelix_core::textobject;
                let range = textobject::textobject_word(
                    text,
                    doc.selection(view.id).primary(),
                    textobject::TextObject::Inside,
                    1,
                    false,
                );
                let line = text.slice(range.from()..range.to()).to_string();
                if !line.is_empty() {
                    self.insert_str(line.as_str(), cx.editor);
                    (self.callback_fn)(cx, &self.line, PromptEvent::Update);
                }
            }
            key!(Enter) => {
                if self.selection.is_some() && self.is_after_separator() {
                    self.recalculate_completion(cx.editor);
                } else {
                    let last_item = self
                        .first_history_completion(cx.editor)
                        .map(|entry| entry.to_string())
                        .unwrap_or_else(|| String::from(""));

                    // handle executing with last command in history if nothing entered
                    let input = if self.line.is_empty() {
                        &last_item
                    } else {
                        if last_item != self.line {
                            // store in history
                            if let Some(register) = self.history_register
                                && let Err(err) =
                                    cx.editor.registers.push(register, self.line.clone())
                            {
                                cx.editor.set_error(err.to_string());
                            };
                        }

                        &self.line
                    };

                    (self.callback_fn)(cx, input, PromptEvent::Validate);

                    return close_fn;
                }
            }
            ctrl!('p') | key!(Up) => {
                if let Some(register) = self.history_register {
                    self.change_history(cx, register, CompletionDirection::Backward);
                }
            }
            ctrl!('n') | key!(Down) => {
                if let Some(register) = self.history_register {
                    self.change_history(cx, register, CompletionDirection::Forward);
                }
            }
            key!(Tab) => {
                self.change_completion_selection(CompletionDirection::Forward);
                // if single completion candidate is a directory list content in completion
                if self.completion.len() == 1 && self.is_after_separator() {
                    self.recalculate_completion(cx.editor);
                }
                (self.callback_fn)(cx, &self.line, PromptEvent::Update)
            }
            shift!(Tab) => {
                self.change_completion_selection(CompletionDirection::Backward);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update)
            }
            ctrl!('q') => self.exit_selection(),
            ctrl!('r') => {
                self.completed_line = (self.line.clone(), self.cursor);
                self.completion = cx
                    .editor
                    .registers
                    .iter_preview()
                    .map(|(ch, preview)| (0.., format!("{} {}", ch, preview).into()))
                    .collect();
                self.next_char_handler = Some(Box::new(|prompt, c, context| {
                    prompt.insert_str(
                        &context
                            .editor
                            .registers
                            .first(c, context.editor)
                            .unwrap_or_default(),
                        context.editor,
                    );
                }));
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
                return EventResult::Consumed(None);
            }
            // any char event that's not mapped to any other combo
            KeyEvent {
                code: KeyCode::Char(c),
                modifiers: _,
            } => {
                self.insert_char(c, cx);
                (self.callback_fn)(cx, &self.line, PromptEvent::Update);
            }
            _ => (),
        };

        EventResult::Consumed(None)
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        let is_floating = cx.editor.config().command_line == CommandLineStyle::Floating;
        let (min_width, min_height) = MIN_FLOATING_SIZE;
        if is_floating && area.width >= min_width && area.height >= min_height {
            self.render_floating(area, surface, cx);
        } else {
            self.render_prompt(area, surface, cx);
        }
    }

    fn cursor(&self, _area: Rect, editor: &Editor) -> (Option<Position>, CursorKind) {
        // Where the line was drawn, which comes first.
        let mut col = self.line_area.x as usize + self.line[self.anchor..self.cursor].width();

        // ensure the cursor does not go beyond elipses
        if self.truncate_end
            && self.line[self.anchor..self.cursor].width() >= self.line_area.width as usize
        {
            col = col.saturating_sub(1);
        }

        if self.truncate_start && self.cursor == self.anchor {
            col += self.line[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, |g| g.width());
        }

        (
            Some(Position::new(self.line_area.y as usize, col)),
            editor.config().cursor_shape.from_mode(Mode::Insert),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_completion_replaces_the_word_at_the_cursor() {
        let complete = |line: &str, start, completion: &str| {
            let cursor = line.find('|').unwrap();
            let (mut line, cursor) =
                complete_line(&line.replace('|', ""), cursor, start, completion);
            line.insert(cursor, '|');
            line
        };
        assert_eq!(complete("|", 0, "open"), "open|");
        assert_eq!(complete("op|", 0, "open"), "open|");
        assert_eq!(complete("op| file", 0, "open"), "open| file");
        assert_eq!(complete("o|pe file", 0, "open"), "open| file");
        assert_eq!(complete("open ma|.rs b", 5, "main.rs"), "open main.rs| b");
        assert_eq!(complete("open 'é|e\u{301}'", 6, "éa"), "open 'éa|'");
        assert_eq!(
            complete("echo %{cur|}", 7, "cursor_line"),
            "echo %{cursor_line|}"
        );
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            complete(&format!("open s|r{sep}a"), 5, &format!("src{sep}")),
            format!("open src{sep}|a")
        );
        assert_eq!(
            complete("open a|", 5, &format!("'a b{sep}'")),
            format!("open 'a b{sep}|'")
        );
    }

    #[test]
    fn floating_parts_fit_between_the_edges() {
        for height in 10..40 {
            for (rows, doc_rows) in [(0, 0), (10, 0), (0, 5), (10, 30)] {
                for at_bottom in [false, true] {
                    let viewport = Rect::new(0, 0, 60, height);
                    let layout = FloatingLayout::new(viewport, rows, doc_rows, at_bottom);
                    let inner = layout.area.inner(Margin::all(1));
                    assert!(layout.area.bottom() <= height - 2);
                    let parts = [layout.line, layout.completions, layout.doc];
                    for part in parts.iter().filter(|part| part.height > 0) {
                        assert_eq!(part.intersection(inner), *part, "{layout:?}");
                    }
                    // All rows are used, and there is one between two parts.
                    let used: u16 = parts.iter().map(|part| part.height).sum();
                    let count = parts.iter().filter(|part| part.height > 0).count() as u16;
                    assert_eq!(inner.height, used + count - 1, "{layout:?}");
                }
            }
        }
    }

    #[test]
    fn scrolled_line_shows_the_cursor() {
        let lines = ["a".repeat(30), "é你".repeat(15), "👨‍👩‍👧e\u{301}\t".repeat(9)];
        for line in &lines {
            let mut cursors: Vec<_> = line.grapheme_indices(true).map(|(idx, _)| idx).collect();
            cursors.push(line.len());
            // The widest character needs two columns.
            for width in 2..12 {
                // The previous anchor can come from another line.
                for anchor in 0..40 {
                    for &cursor in &cursors {
                        let start = scroll_line(line, cursor, anchor, width);
                        assert!(start <= cursor);
                        let shown = &line[start..cursor];
                        assert!(shown.width() <= width, "{shown:?} in {width} columns");
                    }
                }
            }
        }
        for cursor in [0, 3] {
            assert!(scroll_line("你你", cursor, 1, 0) <= cursor);
        }
        assert_eq!(scroll_line("short", 5, 3, 10), 0);
        assert_eq!(scroll_line(&lines[0], 30, 0, 10), 20);
        assert_eq!(scroll_line(&lines[0], 15, 0, 10), 6);
    }
}
