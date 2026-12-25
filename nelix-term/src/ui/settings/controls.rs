//! The form controls of the settings menu. They know nothing about settings: a control holds what
//! is chosen or typed, and says when that changes and when the user is done.

use nelix_core::{
    fuzzy::fuzzy_match,
    unicode::{segmentation::UnicodeSegmentation, width::UnicodeWidthStr},
};
use nelix_view::{
    Theme,
    graphics::{Rect, Style},
    input::KeyEvent,
    keyboard::{KeyCode, KeyModifiers},
};
use tui::buffer::Buffer as Surface;

use crate::{alt, ctrl, key, shift};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing that matters to others.
    Open,
    /// The choice or the text is a different one now, which can be shown to the user.
    Changed,
    Done,
    Cancel,
}

/// Something to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub help: String,
}

impl Item {
    pub fn new(label: impl Into<String>, help: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            help: help.into(),
        }
    }
}

pub enum Control {
    Dropdown(Dropdown),
    Input(Input),
    Checklist(Checklist),
    Entries(Entries),
    Capture(Capture),
}

impl Control {
    pub fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        match self {
            Self::Dropdown(control) => control.handle_key(key),
            Self::Input(control) => control.handle_key(key),
            Self::Checklist(control) => control.handle_key(key),
            Self::Entries(control) => control.handle_key(key),
            Self::Capture(control) => control.handle_key(key),
        }
    }

    pub fn paste(&mut self, text: &str) -> Outcome {
        let line = text.lines().next().unwrap_or_default();
        match self {
            Self::Dropdown(control) => control.filter.insert(line),
            Self::Input(control) => control.insert(line),
            Self::Entries(control) => match &mut control.editing {
                Some(input) => input.insert(line),
                None => return Outcome::Open,
            },
            Self::Checklist(_) | Self::Capture(_) => return Outcome::Open,
        }
        if let Self::Dropdown(control) = self {
            control.update_matches();
        }
        Outcome::Changed
    }

    /// The column and the row of the cursor.
    pub fn render(
        &mut self,
        area: Rect,
        surface: &mut Surface,
        theme: &Theme,
    ) -> Option<(u16, u16)> {
        match self {
            Self::Dropdown(control) => control.render(area, surface, theme),
            Self::Input(control) => control.render(area, surface, theme.get("ui.text")),
            Self::Checklist(control) => {
                control.render(area, surface, theme);
                None
            }
            Self::Entries(control) => control.render(area, surface, theme),
            Self::Capture(control) => {
                control.render(area, surface, theme);
                None
            }
        }
    }

    /// What the user can do, and about the selected item.
    pub fn help(&self) -> (&str, &'static str) {
        match self {
            Self::Dropdown(control) => {
                let help = control
                    .selected()
                    .map(|index| control.items[index].help.as_str());
                (
                    help.unwrap_or_default(),
                    "Type to filter  Enter: choose  Esc: cancel",
                )
            }
            Self::Input(Input {
                is_number: true, ..
            }) => ("", "Up/Down: change  Enter: save  Esc: cancel"),
            Self::Input(_) => ("", "Enter: save  Esc: cancel"),
            Self::Checklist(control) => {
                let help = control.items.get(control.list.selected);
                (
                    help.map_or("", |(item, _)| item.help.as_str()),
                    "Space: on or off  a: add again  A-Up/A-Down: move  Enter: save  Esc: cancel",
                )
            }
            Self::Entries(Entries {
                editing: Some(_), ..
            }) => ("", "Enter: keep  Esc: cancel"),
            Self::Entries(_) => (
                "",
                "Enter: change  d: remove  A-Up/A-Down: move  Esc: cancel",
            ),
            Self::Capture(_) => (
                "Press the new keys, one after the other",
                "Enter: save  Backspace: remove the last key  Esc: cancel",
            ),
        }
    }
}

/// The selected row of a list and the part of the list that is visible.
#[derive(Debug, Clone, Copy, Default)]
pub struct List {
    pub selected: usize,
    pub scroll: usize,
}

impl List {
    pub fn move_by(&mut self, rows: isize, len: usize) {
        let last = len.saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(rows).min(last);
    }

    /// Moves to the next row, and from the last one to the first.
    pub fn step(&mut self, forward: bool, len: usize) {
        if len == 0 {
            return;
        }
        let step = if forward { 1 } else { len - 1 };
        self.selected = (self.selected + step) % len;
    }

    /// The rows that fit in a number of lines, with the selected one among them.
    pub fn visible(&mut self, height: u16, len: usize) -> std::ops::Range<usize> {
        let height = usize::from(height);
        self.selected = self.selected.min(len.saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(height))
            .min(len.saturating_sub(height));
        self.scroll..(self.scroll + height).min(len)
    }

    fn handle_key(&mut self, key: KeyEvent, len: usize) -> bool {
        match key {
            key!(Down) | ctrl!('n') | key!(Tab) => self.step(true, len),
            key!(Up) | ctrl!('p') | shift!(Tab) => self.step(false, len),
            key!(PageDown) => self.move_by(10, len),
            key!(PageUp) => self.move_by(-10, len),
            _ => return false,
        }
        true
    }
}

/// Draws a row over the full width.
pub fn draw_row(area: Rect, line: u16, text: &str, style: Style, surface: &mut Surface) {
    if line >= area.height {
        return;
    }
    let row = area.clip_top(line).with_height(1);
    surface.set_style(row, style);
    surface.set_stringn(row.x, row.y, text, usize::from(row.width), style);
}

fn row_style(theme: &Theme, is_selected: bool) -> Style {
    theme.get(if is_selected {
        "ui.menu.selected"
    } else {
        "ui.text"
    })
}

/// One item of a list, which can be filtered by typing.
pub struct Dropdown {
    items: Vec<Item>,
    filter: Input,
    /// The items that match the filter.
    matches: Vec<usize>,
    list: List,
}

impl Dropdown {
    pub fn new(items: Vec<Item>, current: Option<usize>) -> Self {
        Self {
            matches: (0..items.len()).collect(),
            list: List {
                selected: current.unwrap_or(0),
                scroll: 0,
            },
            items,
            filter: Input::new(String::new()),
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.matches.get(self.list.selected).copied()
    }

    pub fn selected_label(&self) -> Option<&str> {
        self.selected()
            .map(|index| self.items[index].label.as_str())
    }

    fn update_matches(&mut self) {
        let last = self.selected();
        self.matches = if self.filter.text.is_empty() {
            (0..self.items.len()).collect()
        } else {
            struct Entry<'a>(usize, &'a str);
            impl AsRef<str> for Entry<'_> {
                fn as_ref(&self) -> &str {
                    self.1
                }
            }
            let items = self.items.iter().enumerate();
            let entries = items.map(|(index, item)| Entry(index, &item.label));
            fuzzy_match(&self.filter.text, entries, false)
                .into_iter()
                .map(|(entry, _)| entry.0)
                .collect()
        };
        // Without a filter, the item stays selected. With one, the best match is.
        self.list.selected = if self.filter.text.is_empty() {
            let position = self.matches.iter().position(|index| Some(*index) == last);
            position.unwrap_or(0)
        } else {
            0
        };
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        if self.list.handle_key(key, self.matches.len()) {
            return Outcome::Changed;
        }
        match self.filter.handle_key(key) {
            Outcome::Changed => {
                self.update_matches();
                Outcome::Changed
            }
            Outcome::Done if self.matches.is_empty() => Outcome::Open,
            outcome => outcome,
        }
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) -> Option<(u16, u16)> {
        let list = area.clip_top(2);
        let visible = self.list.visible(list.height, self.matches.len());
        let selected = self.list.selected;
        for (line, index) in visible.enumerate() {
            let item = &self.items[self.matches[index]];
            let style = row_style(theme, index == selected);
            draw_row(
                list,
                line as u16,
                &format!(" {}", item.label),
                style,
                surface,
            );
        }
        if self.matches.is_empty() {
            let style = theme.get("ui.text.inactive");
            draw_row(list, 0, " Nothing found", style, surface);
        }
        self.filter.render(area, surface, theme.get("ui.text"))
    }
}

/// A line of text.
#[derive(Default)]
pub struct Input {
    text: String,
    /// In bytes.
    cursor: usize,
    /// Whether the arrow keys count.
    pub is_number: bool,
    /// What is wrong with the text.
    pub error: Option<String>,
}

impl Input {
    pub fn new(text: String) -> Self {
        Self {
            cursor: text.len(),
            text,
            ..Self::default()
        }
    }

    pub fn number(text: String) -> Self {
        Self {
            is_number: true,
            ..Self::new(text)
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn insert(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
    }

    fn previous(&self) -> usize {
        let mut graphemes = self.text[..self.cursor].grapheme_indices(true);
        graphemes.next_back().map_or(0, |(index, _)| index)
    }

    fn next(&self) -> usize {
        let rest = &self.text[self.cursor..];
        self.cursor + rest.graphemes(true).next().map_or(0, str::len)
    }

    fn count(&mut self, step: i64) -> Outcome {
        let Ok(number) = self.text.parse::<i64>() else {
            return Outcome::Open;
        };
        self.text = number.saturating_add(step).to_string();
        self.cursor = self.text.len();
        Outcome::Changed
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        match key {
            key!(Esc) | ctrl!('c') => return Outcome::Cancel,
            key!(Enter) => return Outcome::Done,
            key!(Up) if self.is_number => return self.count(1),
            key!(Down) if self.is_number => return self.count(-1),
            key!(Left) | ctrl!('b') => self.cursor = self.previous(),
            key!(Right) | ctrl!('f') => self.cursor = self.next(),
            key!(Home) | ctrl!('a') => self.cursor = 0,
            key!(End) | ctrl!('e') => self.cursor = self.text.len(),
            key!(Backspace) | shift!(Backspace) | ctrl!('h') if self.cursor > 0 => {
                let start = self.previous();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
                return Outcome::Changed;
            }
            key!(Delete) => {
                self.text.replace_range(self.cursor..self.next(), "");
                return Outcome::Changed;
            }
            ctrl!('u') => {
                self.text.replace_range(..self.cursor, "");
                self.cursor = 0;
                return Outcome::Changed;
            }
            KeyEvent {
                code: KeyCode::Char(c),
                modifiers,
            } if (modifiers - KeyModifiers::SHIFT).is_empty() => {
                self.insert(c.encode_utf8(&mut [0; 4]));
                return Outcome::Changed;
            }
            _ => {}
        }
        Outcome::Open
    }

    pub fn render(&self, area: Rect, surface: &mut Surface, style: Style) -> Option<(u16, u16)> {
        if area.width < 3 || area.height == 0 {
            return None;
        }
        // Keep the cursor visible in a long text.
        let width = usize::from(area.width - 2);
        let mut start = 0;
        for (index, _) in self.text.grapheme_indices(true) {
            start = index;
            if index >= self.cursor || self.text[index..self.cursor].width() < width {
                break;
            }
        }
        surface.set_stringn(area.x + 1, area.y, &self.text[start..], width, style);
        let column = self.text[start.min(self.cursor)..self.cursor].width() as u16;
        Some((area.x + 1 + column, area.y))
    }
}

/// Items that are switched on or off and have an order.
pub struct Checklist {
    items: Vec<(Item, bool)>,
    list: List,
}

impl Checklist {
    /// `chosen` has the indices of the items that are on, in their order.
    pub fn new(items: Vec<Item>, chosen: &[usize]) -> Self {
        let on = chosen.iter().filter_map(|index| items.get(*index));
        let off = items.iter().enumerate();
        let off = off.filter(|(index, _)| !chosen.contains(index));
        let on: Vec<_> = on.map(|item| (item.clone(), true)).collect();
        let off = off.map(|(_, item)| (item.clone(), false));
        Self {
            items: on.into_iter().chain(off).collect(),
            list: List::default(),
        }
    }

    pub fn chosen(&self) -> Vec<&str> {
        let chosen = self.items.iter().filter(|(_, is_on)| *is_on);
        chosen.map(|(item, _)| item.label.as_str()).collect()
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        match key {
            key!(Esc) | ctrl!('c') => return Outcome::Cancel,
            key!(Enter) => return Outcome::Done,
            key!(' ') => {
                if let Some((_, is_on)) = self.items.get_mut(self.list.selected) {
                    *is_on = !*is_on;
                }
                return Outcome::Changed;
            }
            // Some items make sense more than once, such as a separator.
            key!('a') => {
                if let Some((item, _)) = self.items.get(self.list.selected) {
                    let item = item.clone();
                    self.items.insert(self.list.selected + 1, (item, true));
                    self.list.selected += 1;
                }
                return Outcome::Changed;
            }
            alt!(Up) | alt!(Down) => {
                return move_entry(&mut self.items, &mut self.list, key == alt!(Down));
            }
            _ => {
                self.list.handle_key(key, self.items.len());
            }
        }
        Outcome::Open
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        let visible = self.list.visible(area.height, self.items.len());
        for (line, index) in visible.enumerate() {
            let (item, is_on) = &self.items[index];
            let mark = if *is_on { "[x]" } else { "[ ]" };
            let style = row_style(theme, index == self.list.selected);
            let text = format!(" {mark} {}", item.label);
            draw_row(area, line as u16, &text, style, surface);
        }
    }
}

fn move_entry<T>(entries: &mut [T], list: &mut List, down: bool) -> Outcome {
    let from = list.selected;
    let to = if down { from + 1 } else { from.wrapping_sub(1) };
    if from >= entries.len() || to >= entries.len() {
        return Outcome::Open;
    }
    entries.swap(from, to);
    list.selected = to;
    Outcome::Changed
}

/// A list of texts.
pub struct Entries {
    entries: Vec<String>,
    list: List,
    editing: Option<Input>,
    /// What is wrong with the entries.
    pub error: Option<String>,
}

const ADD_ENTRY: &str = "Add an entry";
const SAVE_ENTRIES: &str = "Save";

impl Entries {
    pub fn new(entries: Vec<String>) -> Self {
        Self {
            entries,
            list: List::default(),
            editing: None,
            error: None,
        }
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        let selected = self.list.selected;
        if let Some(input) = &mut self.editing {
            match input.handle_key(key) {
                Outcome::Done => {
                    let text = std::mem::take(&mut input.text);
                    self.editing = None;
                    match self.entries.get_mut(selected) {
                        Some(entry) => *entry = text,
                        None => {
                            self.entries.push(text);
                            self.list.selected += 1;
                        }
                    }
                    return Outcome::Changed;
                }
                Outcome::Cancel => self.editing = None,
                Outcome::Open | Outcome::Changed => {}
            }
            return Outcome::Open;
        }
        match key {
            key!(Esc) | ctrl!('c') => return Outcome::Cancel,
            // After the entries come the rows to add one and to save.
            key!(Enter) if selected > self.entries.len() => return Outcome::Done,
            key!(Enter) => {
                let text = self.entries.get(selected).cloned().unwrap_or_default();
                self.editing = Some(Input::new(text));
            }
            key!('d') | key!(Delete) if selected < self.entries.len() => {
                self.entries.remove(selected);
                return Outcome::Changed;
            }
            alt!(Up) | alt!(Down) => {
                return move_entry(&mut self.entries, &mut self.list, key == alt!(Down));
            }
            _ => {
                self.list.handle_key(key, self.entries.len() + 2);
            }
        }
        Outcome::Open
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) -> Option<(u16, u16)> {
        let mut cursor = None;
        let visible = self.list.visible(area.height, self.entries.len() + 2);
        for (line, index) in visible.enumerate() {
            let line = line as u16;
            let is_selected = index == self.list.selected;
            if is_selected && let Some(input) = &self.editing {
                let row = area.clip_top(line).with_height(1);
                cursor = input.render(row, surface, theme.get("ui.text"));
                continue;
            }
            let text = match index.checked_sub(self.entries.len()) {
                None => format!(" {}", self.entries[index]),
                Some(0) => format!(" + {ADD_ENTRY}"),
                Some(_) => format!(" {SAVE_ENTRIES}"),
            };
            draw_row(area, line, &text, row_style(theme, is_selected), surface);
        }
        cursor
    }
}

/// Keys that are pressed one after the other.
#[derive(Default)]
pub struct Capture {
    keys: Vec<KeyEvent>,
    /// What would stop working.
    pub warning: Option<String>,
}

impl Capture {
    pub fn keys(&self) -> &[KeyEvent] {
        &self.keys
    }

    fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        // Enter and Backspace can be bound too, so they are only special after another key.
        match key {
            key!(Esc) => return Outcome::Cancel,
            key!(Enter) if !self.keys.is_empty() => return Outcome::Done,
            key!(Backspace) if !self.keys.is_empty() => {
                self.keys.pop();
            }
            _ => self.keys.push(key),
        }
        Outcome::Changed
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, theme: &Theme) {
        let keys = crate::keymap::editing::keys_text(&self.keys);
        draw_row(
            area,
            0,
            &format!(" {keys}"),
            theme.get("ui.text.focus"),
            surface,
        );
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn press(control: &mut Control, keys: &str) -> Outcome {
        let keys = nelix_view::input::parse_macro(keys).unwrap();
        keys.into_iter()
            .fold(Outcome::Open, |_, key| control.handle_key(key))
    }

    fn items(labels: &[&str]) -> Vec<Item> {
        labels.iter().map(|label| Item::new(*label, "")).collect()
    }

    #[test]
    fn a_dropdown_is_filtered_by_typing() {
        let dropdown = Dropdown::new(items(&["block", "bar", "underline"]), Some(1));
        let mut control = Control::Dropdown(dropdown);
        let selected = |control: &Control| match control {
            Control::Dropdown(dropdown) => dropdown.selected_label().map(str::to_owned),
            _ => None,
        };
        assert_eq!(selected(&control).as_deref(), Some("bar"));
        assert_eq!(press(&mut control, "<down>"), Outcome::Changed);
        assert_eq!(selected(&control).as_deref(), Some("underline"));
        assert_eq!(press(&mut control, "bl"), Outcome::Changed);
        assert_eq!(selected(&control).as_deref(), Some("block"));
        assert_eq!(press(&mut control, "zzz"), Outcome::Changed);
        assert_eq!(selected(&control), None);
        assert_eq!(press(&mut control, "<ret>"), Outcome::Open);
        assert_eq!(press(&mut control, "<C-u>"), Outcome::Changed);
        assert_eq!(press(&mut control, "<ret>"), Outcome::Done);
    }

    #[test]
    fn text_can_be_edited_anywhere() {
        let mut control = Control::Input(Input::new("añb".to_owned()));
        press(&mut control, "<left><left>x<right><backspace>");
        let Control::Input(input) = &control else {
            unreachable!()
        };
        assert_eq!(input.text(), "axb");
    }

    #[test]
    fn the_arrows_count() {
        let mut control = Control::Input(Input::number("9".to_owned()));
        assert_eq!(press(&mut control, "<up><up><down>"), Outcome::Changed);
        let Control::Input(input) = &control else {
            unreachable!()
        };
        assert_eq!(input.text(), "10");
    }

    #[test]
    fn a_checklist_keeps_the_order() {
        let checklist = Checklist::new(items(&["a", "b", "c"]), &[2, 0]);
        assert_eq!(checklist.chosen(), ["c", "a"]);
        let mut control = Control::Checklist(checklist);
        press(&mut control, "<A-down><down><space>");
        let Control::Checklist(checklist) = &control else {
            unreachable!()
        };
        assert_eq!(checklist.chosen(), ["a", "c", "b"]);
    }

    #[test]
    fn entries_are_added_changed_and_removed() {
        let mut control = Control::Entries(Entries::new(vec!["a".to_owned(), "b".to_owned()]));
        press(&mut control, "<ret>x<ret><down>d<ret>new<ret>");
        let Control::Entries(entries) = &control else {
            unreachable!()
        };
        assert_eq!(entries.entries(), ["ax", "new"]);
        // The row to add another one is selected now, and the one to save is below.
        assert_eq!(press(&mut control, "<down><ret>"), Outcome::Done);
    }

    #[test]
    fn enter_can_be_captured_first() {
        let mut control = Control::Capture(Capture::default());
        assert_eq!(
            press(&mut control, "<ret><C-a>x<backspace>"),
            Outcome::Changed
        );
        let Control::Capture(capture) = &control else {
            unreachable!()
        };
        let text = crate::keymap::editing::keys_text(capture.keys());
        assert_eq!(text, "ret C-a");
        assert_eq!(press(&mut control, "<ret>"), Outcome::Done);
    }

    #[test]
    fn the_selected_row_stays_visible() {
        let mut list = List::default();
        assert_eq!(list.visible(3, 10), 0..3);
        list.selected = 5;
        assert_eq!(list.visible(3, 10), 3..6);
        list.selected = 4;
        assert_eq!(list.visible(3, 10), 3..6);
        assert_eq!(list.visible(20, 10), 0..10);
        assert_eq!(list.visible(0, 10).len(), 0);
        assert_eq!(list.visible(5, 0), 0..0);
    }
}
