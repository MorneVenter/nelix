//! The settings menu: it shows every setting, the theme, the key bindings and the languages, and
//! saves what is changed to the config files.

mod controls;
mod files;
mod rows;
mod value;
mod view;

use nelix_loader::config_file::{ConfigFile, Error};
use nelix_tools::{FormatterOption, Language, List as ToolList, ServerOption};
use nelix_view::{
    Editor,
    document::Mode,
    editor::{
        Config as EditorConfig, ConfigEvent,
        settings::{Category, Setting},
    },
    graphics::{CursorKind, Rect},
    input::{KeyEvent, MouseButton, MouseEvent, MouseEventKind},
};
use serde_json::Value;
use tui::buffer::Buffer as Surface;

use self::{
    controls::{Capture, Control, Dropdown, Input, Item, List, Outcome},
    files::{Files, Scope, ThemePart},
    rows::{PAGES, Page, Part, Row, Target},
};
use crate::{
    commands::MappableCommand,
    compositor::{Callback, Component, Compositor, Context, Event, EventResult},
    config::saving,
    ctrl, key,
    keymap::editing::{self, Binding},
    language_setup::{
        self, Choices, Status,
        install::{self, Work},
    },
    shift,
};

pub const ID: &str = "settings";

const LANGUAGES_BOOK: &str = "https://morneventer.github.io/nelix/guides/adding_languages.html";

pub struct Settings {
    page: Page,
    rows: Vec<Row>,
    list: List,
    search: Search,
    scope: Scope,
    files: Files,
    /// The control that is open over the menu.
    form: Option<Form>,
    /// Changes when a tool was installed or removed.
    generation: usize,
    layout: view::Layout,
}

#[derive(Default)]
struct Search {
    input: Input,
    is_typing: bool,
    /// Everything that can be found.
    pages: Vec<(Page, Vec<Row>)>,
}

impl Search {
    fn is_active(&self) -> bool {
        self.is_typing || !self.input.text().is_empty()
    }
}

struct Form {
    title: String,
    control: Control,
    purpose: Purpose,
    /// The settings to go back to.
    before: Box<EditorConfig>,
}

/// What is done with the value of a control.
enum Purpose {
    Setting(&'static Setting),
    Theme(ThemePart),
    /// The text of a `:` command to bind.
    Command,
    /// The mode for a new binding.
    Mode(Vec<MappableCommand>),
    Keys {
        binding: Binding,
        /// Whether the keys that it has now stop working.
        replaces: bool,
    },
    Part(&'static Language, Part),
}

pub fn open(editor: &mut Editor) -> Settings {
    Settings::new(editor, PAGES[0])
}

impl Settings {
    fn new(editor: &mut Editor, page: Page) -> Self {
        let mut settings = Self {
            page,
            rows: Vec::new(),
            list: List::default(),
            search: Search::default(),
            scope: Scope::User,
            files: Files::read(editor),
            form: None,
            generation: install::generation(),
            layout: view::Layout::default(),
        };
        settings.update_rows(editor);
        settings
    }

    fn update_rows(&mut self, editor: &mut Editor) {
        let config = editor.pending_config();
        if self.search.is_active() {
            self.search.pages = rows::all_rows(&self.files, &config);
            self.rows = rows::search(&self.search.pages, self.search.input.text());
        } else {
            self.rows = rows::rows(self.page, &self.files, &config);
        }
        self.skip_headings(true);
    }

    /// Reads the files again, after they or the tools changed.
    fn reload(&mut self, editor: &mut Editor) {
        self.generation = install::generation();
        self.files = Files::read(editor);
        self.update_rows(editor);
    }

    fn show_page(&mut self, page: Page, editor: &mut Editor) {
        self.page = page;
        self.search = Search::default();
        self.list = List::default();
        self.update_rows(editor);
    }

    fn row(&self) -> Option<&Row> {
        self.rows
            .get(self.list.selected)
            .filter(|row| !row.is_heading())
    }

    /// Selects the next row that isn't a heading, or the closest one before if there is none.
    fn skip_headings(&mut self, forward: bool) {
        let selected = self.list.selected.min(self.rows.len().saturating_sub(1));
        let is_row = |index: &usize| self.rows.get(*index).is_some_and(|row| !row.is_heading());
        let mut after = selected..self.rows.len();
        let mut before = (0..selected).rev();
        let found = if forward {
            after.find(is_row).or_else(|| before.find(is_row))
        } else {
            std::iter::once(selected)
                .chain(before)
                .find(is_row)
                .or_else(|| after.find(is_row))
        };
        self.list.selected = found.unwrap_or(0);
    }

    fn move_by(&mut self, rows: isize) {
        self.list.move_by(rows, self.rows.len());
        self.skip_headings(rows >= 0);
    }

    fn next_page(&mut self, forward: bool, editor: &mut Editor) {
        let current = PAGES.iter().position(|page| self.is_page(*page));
        let step = if forward { 1 } else { PAGES.len() - 1 };
        let next = (current.unwrap_or(0) + step) % PAGES.len();
        self.show_page(PAGES[next], editor);
    }

    /// Whether this is the page in the list of pages that is shown.
    fn is_page(&self, page: Page) -> bool {
        match (page, self.page) {
            (Page::Category(category), Page::Category(shown)) => category == shown,
            (Page::Category(category), Page::Language(_) | Page::Tools) => {
                category == Category::Languages
            }
            (page, shown) => matches!((page, shown), (Page::Keys, Page::Keys)),
        }
    }

    fn handle_key(&mut self, key: KeyEvent, cx: &mut Context) -> Option<Callback> {
        if self.form.is_some() {
            self.handle_form_key(key, cx);
            return None;
        }
        if self.search.is_typing {
            match key {
                key!(Up) | ctrl!('p') => self.move_by(-1),
                key!(Down) | ctrl!('n') | key!(Tab) => {
                    self.search.is_typing = false;
                    self.move_by(isize::from(key != key!(Tab)));
                }
                _ => match self.search.input.handle_key(key) {
                    Outcome::Changed => self.update_search(),
                    Outcome::Done => {
                        self.search.is_typing = false;
                        self.activate(cx);
                    }
                    Outcome::Cancel => self.show_page(self.page, cx.editor),
                    Outcome::Open => {}
                },
            }
            return None;
        }
        match key {
            key!(Esc) | key!('q') | ctrl!('c') => return self.go_back(cx.editor),
            key!('/') | ctrl!('f') => {
                self.search.is_typing = true;
                self.update_rows(cx.editor);
            }
            key!('j') | key!(Down) | ctrl!('n') => self.move_by(1),
            key!('k') | key!(Up) | ctrl!('p') => self.move_by(-1),
            key!(PageDown) | ctrl!('d') => self.move_by(10),
            key!(PageUp) | ctrl!('u') => self.move_by(-10),
            key!(Home) => self.move_by(isize::MIN),
            key!(End) => self.move_by(isize::MAX),
            key!(Tab) | key!('l') | key!(Right) => self.next_page(true, cx.editor),
            shift!(Tab) | key!('h') | key!(Left) => self.next_page(false, cx.editor),
            key!(Enter) | key!(' ') => self.activate(cx),
            key!('r') => self.reset(cx.editor),
            key!('w') => self.switch_scope(cx.editor),
            key!('o') => return Some(self.open_file(cx.editor)),
            key!('a') => {
                if let Some(Target::Binding(binding)) = self.row().map(|row| &row.target) {
                    self.capture(binding.clone(), false, cx.editor);
                }
            }
            key!('d') | key!(Delete) => self.remove(cx.editor),
            key!('b') => {
                if let Some(Target::Tool(tool)) = self.row().map(|row| &row.target) {
                    let work = Work::RollBack(tool.clone());
                    install::start(cx.editor, tool.clone(), work, |_| Ok(()));
                }
            }
            key!('x') => {
                if let Some(job) = self.row().and_then(job_name) {
                    install::cancel(&job);
                }
            }
            _ => {}
        }
        None
    }

    fn update_search(&mut self) {
        self.rows = rows::search(&self.search.pages, self.search.input.text());
        self.list = List::default();
        self.skip_headings(true);
    }

    fn go_back(&mut self, editor: &mut Editor) -> Option<Callback> {
        if self.search.is_active() {
            self.show_page(self.page, editor);
        } else if matches!(self.page, Page::Language(_) | Page::Tools) {
            self.show_page(Page::Category(Category::Languages), editor);
        } else {
            return Some(close());
        }
        None
    }

    fn switch_scope(&mut self, editor: &mut Editor) {
        self.scope = match self.scope {
            Scope::Workspace => Scope::User,
            Scope::User if files::is_workspace_trusted(editor) => Scope::Workspace,
            Scope::User => {
                editor.set_error(
                    "This workspace isn't trusted, so it can't have settings. See :workspace-trust",
                );
                return;
            }
        };
    }

    fn open_file(&self, editor: &mut Editor) -> Callback {
        let is_language = match self.row().map(|row| &row.target) {
            Some(Target::Language(_) | Target::Part(..) | Target::ByHand) => true,
            Some(_) => false,
            None => matches!(self.page, Page::Language(_)),
        };
        let file = if is_language {
            self.scope.languages_file()
        } else {
            self.scope.config_file()
        };
        if let Err(err) = editor.open(&file, nelix_view::editor::Action::Replace) {
            editor.set_error(err.to_string());
        }
        close()
    }

    /// Changes what is selected, or opens the control for it.
    fn activate(&mut self, cx: &mut Context) {
        let Some(row) = self.row() else {
            return;
        };
        let title = row.label.clone();
        match row.target.clone() {
            Target::Heading => {}
            Target::Setting(setting) => self.change_setting(setting, title, cx.editor),
            Target::Theme(part) => {
                let names = crate::ui::completers::theme_names();
                let current = cx.editor.theme.name();
                let name = part
                    .name(self.files.config.theme.as_ref())
                    .unwrap_or(current);
                let current = names.iter().position(|other| other == name);
                let items = names.into_iter().map(|name| Item::new(name, "")).collect();
                let control = Control::Dropdown(Dropdown::new(items, current));
                self.open_form(title, control, Purpose::Theme(part), cx.editor);
            }
            Target::Binding(binding) | Target::SwitchedOff(binding) => {
                self.capture(binding, true, cx.editor);
            }
            Target::Unbound(command) => self.choose_mode(vec![command], cx.editor),
            Target::NewCommand => {
                let control = Control::Input(Input::new(":".to_owned()));
                self.open_form(title, control, Purpose::Command, cx.editor);
            }
            Target::Language(language) => self.activate_language(language, cx.editor),
            Target::Part(language, part) => self.change_part(language, part, title, cx.editor),
            Target::ByHand => {
                let url = LANGUAGES_BOOK.parse().expect("the address is valid");
                cx.jobs.callback(crate::open_external_url_callback(url));
            }
            Target::Tools => self.show_page(Page::Tools, cx.editor),
            Target::UpdateTools(tools) => {
                let work = Work::Install(tools);
                install::start(cx.editor, title, work, |_| Ok(()));
            }
            Target::Tool(tool) => {
                let work = Work::Install(vec![tool.clone()]);
                install::start(cx.editor, tool, work, |_| Ok(()));
            }
        }
    }

    fn open_form(
        &mut self,
        title: String,
        control: Control,
        purpose: Purpose,
        editor: &mut Editor,
    ) {
        self.form = Some(Form {
            title,
            control,
            purpose,
            before: Box::new(editor.pending_config()),
        });
    }

    fn change_setting(&mut self, setting: &'static Setting, title: String, editor: &mut Editor) {
        let config = editor.pending_config();
        let value = config.setting(setting.name).unwrap_or_default();
        match value::control(&setting.kind, &value) {
            Some(control) => self.open_form(title, control, Purpose::Setting(setting), editor),
            None => {
                let value = Value::Bool(value != Value::Bool(true));
                self.save_setting(setting, Some(&value), editor);
            }
        }
    }

    fn save_setting(&mut self, setting: &Setting, value: Option<&Value>, editor: &mut Editor) {
        // A workspace must not decide whether it is trusted itself.
        let scope = if setting.section() == Some("workspace-trust") {
            Scope::User
        } else {
            self.scope
        };
        let result = saving::edit(editor, &scope.config_file(), |file| {
            files::set_setting(file, setting, value)
        });
        if let Err(err) = result {
            editor.set_error(err.to_string());
            return;
        }
        self.files = Files::read(editor);
        let saved = self.files.config.editor.setting(setting.name);
        if value.is_some() && saved.as_ref() != value {
            editor.set_status("Saved, but this workspace has its own value for it");
        }
        // Other settings may have been changed for this session with `:set`, so they stay.
        let config = editor.pending_config();
        let config = saved.and_then(|saved| config.with_setting(setting.name, saved).ok());
        let event = match config {
            Some(config) if !needs_refresh(setting) => ConfigEvent::Update(Box::new(config)),
            _ => ConfigEvent::Refresh,
        };
        editor.config_events.0.send(event).ok();
        self.update_rows(editor);
    }

    /// Saves something other than a setting to `config.toml`, and uses it.
    fn save(&mut self, editor: &mut Editor, change: impl Fn(&mut ConfigFile) -> Result<(), Error>) {
        match saving::edit(editor, &self.scope.config_file(), change) {
            Ok(()) => {
                editor.config_events.0.send(ConfigEvent::Refresh).ok();
            }
            Err(err) => editor.set_error(err.to_string()),
        }
        self.reload(editor);
    }

    fn reset(&mut self, editor: &mut Editor) {
        let Some(row) = self.row() else {
            return;
        };
        let target = row.target.clone();
        if !rows::is_in_file(&target, &self.files, self.scope) {
            let message = match self.scope {
                Scope::User => "This isn't changed in your settings",
                Scope::Workspace => "This isn't changed in the settings of the workspace",
            };
            editor.set_status(message);
            return;
        }
        match target {
            Target::Setting(setting) => self.save_setting(setting, None, editor),
            Target::Theme(_) => self.save(editor, |file| {
                file.remove(&nelix_loader::config_file::keys("theme"));
                Ok(())
            }),
            Target::Binding(binding) | Target::SwitchedOff(binding) => self.save(editor, |file| {
                editing::reset(file, binding.mode, &binding.keys);
                Ok(())
            }),
            _ => {}
        }
    }

    fn remove(&mut self, editor: &mut Editor) {
        match self.row().map(|row| row.target.clone()) {
            Some(Target::Binding(binding)) => self.save(editor, |file| {
                editing::unbind(file, binding.mode, &binding.keys)
            }),
            Some(Target::Tool(tool)) => {
                let work = Work::Remove(vec![tool.clone()]);
                install::start(editor, tool, work, |_| Ok(()));
            }
            _ => {}
        }
    }

    fn capture(&mut self, binding: Binding, replaces: bool, editor: &mut Editor) {
        let title = format!("{} in {}", binding.text(), rows::mode_name(binding.mode));
        let control = Control::Capture(Capture::default());
        self.open_form(title, control, Purpose::Keys { binding, replaces }, editor);
    }

    fn choose_mode(&mut self, commands: Vec<MappableCommand>, editor: &mut Editor) {
        let items = rows::MODES.map(|mode| Item::new(rows::mode_name(mode), ""));
        let control = Control::Dropdown(Dropdown::new(items.to_vec(), Some(0)));
        self.open_form("Mode".to_owned(), control, Purpose::Mode(commands), editor);
    }

    fn activate_language(&mut self, language: &'static Language, editor: &mut Editor) {
        let config = &self.files.languages;
        match language_setup::status(language, config, &language_setup::is_there) {
            Status::On { .. } => self.show_page(Page::Language(language), editor),
            Status::Off => {
                let choices = Choices::recommended(language);
                language_setup::set_up(editor, language, choices, self.scope.languages_file());
            }
            Status::Unavailable(reason) => editor.set_error(reason),
        }
    }

    fn change_part(
        &mut self,
        language: &'static Language,
        part: Part,
        title: String,
        editor: &mut Editor,
    ) {
        let config = &self.files.languages;
        let file = self.scope.languages_file();
        let choices = Choices::current(language, config, &language_setup::is_there);
        let (items, current) = match part {
            Part::Support => {
                match language_setup::status(language, config, &language_setup::is_there) {
                    Status::On { .. } => language_setup::turn_off(editor, language, file),
                    _ => self.activate_language(language, editor),
                }
                return;
            }
            Part::FormatOnSave => {
                let enable = !language_setup::formats_on_save(language, config);
                let result = saving::edit(editor, &file, |file| {
                    language_setup::set_format_on_save(language, enable, file)
                });
                match result {
                    Ok(()) => {
                        editor.config_events.0.send(ConfigEvent::Refresh).ok();
                    }
                    Err(err) => editor.set_error(err.to_string()),
                }
                self.reload(editor);
                return;
            }
            Part::Server => (
                language.servers.iter().map(server_item).collect(),
                position(&language.servers, choices.server),
            ),
            Part::Linter => {
                let options = language.linters.iter().map(server_item);
                let none = Item::new("None", "");
                let current = position(&language.linters, choices.linter);
                (
                    std::iter::once(none).chain(options).collect(),
                    Some(current.map_or(0, |index| index + 1)),
                )
            }
            Part::Formatter => (
                language.formatters.iter().map(formatter_item).collect(),
                position(&language.formatters, choices.formatter),
            ),
        };
        let control = Control::Dropdown(Dropdown::new(items, current));
        self.open_form(title, control, Purpose::Part(language, part), editor);
    }

    fn handle_form_key(&mut self, key: KeyEvent, cx: &mut Context) {
        let Some(form) = &mut self.form else {
            return;
        };
        let outcome = form.control.handle_key(key);
        self.finish_form_step(outcome, cx.editor);
    }

    fn finish_form_step(&mut self, outcome: Outcome, editor: &mut Editor) {
        match outcome {
            Outcome::Open => {}
            Outcome::Changed => self.preview(editor),
            Outcome::Cancel => {
                if let Some(form) = self.form.take() {
                    form.undo_preview(editor);
                }
            }
            Outcome::Done => {
                if let Some(form) = self.form.take() {
                    self.finish(form, editor);
                }
            }
        }
    }

    /// Shows what the choice would change, and what is wrong with it.
    fn preview(&mut self, editor: &mut Editor) {
        let Some(form) = &mut self.form else {
            return;
        };
        match &form.purpose {
            Purpose::Setting(setting) => {
                let value = value::check(setting, &mut form.control, &form.before);
                if let Some(value) = value
                    && let Ok(config) = form.before.with_setting(setting.name, value)
                {
                    let event = ConfigEvent::Update(Box::new(config));
                    editor.config_events.0.send(event).ok();
                }
            }
            Purpose::Theme(_) => {
                if let Control::Dropdown(dropdown) = &form.control
                    && let Some(name) = dropdown.selected_label()
                    && let Err(err) = preview_theme(editor, name)
                {
                    editor.set_error(err.to_string());
                }
            }
            Purpose::Keys { binding, replaces } => {
                let Control::Capture(capture) = &mut form.control else {
                    return;
                };
                let keys = capture.keys();
                let is_same = *replaces && keys == binding.keys;
                let keymap = self.files.config.keys.get(&binding.mode);
                let conflict = keymap
                    .filter(|_| !is_same && !keys.is_empty())
                    .and_then(|keymap| editing::conflict(keymap, keys, &binding.commands));
                capture.warning = conflict.map(|conflict| conflict.to_string());
            }
            Purpose::Command => {
                if let Control::Input(input) = &mut form.control {
                    input.error = read_command(input.text()).err();
                }
            }
            Purpose::Mode(_) | Purpose::Part(..) => {}
        }
    }

    /// Saves what was chosen. If that isn't possible yet, the form stays open.
    fn finish(&mut self, mut form: Form, editor: &mut Editor) {
        match &form.purpose {
            Purpose::Setting(setting) => {
                let before = form.before.setting(setting.name).unwrap_or_default();
                if let Some(control) = value::custom_control(setting, &form.control, &before) {
                    form.control = control;
                    self.form = Some(form);
                    return;
                }
                match value::check(setting, &mut form.control, &form.before) {
                    Some(value) => {
                        form.undo_preview(editor);
                        self.save_setting(setting, Some(&value), editor);
                    }
                    None => self.form = Some(form),
                }
            }
            Purpose::Theme(part) => {
                let Control::Dropdown(dropdown) = &form.control else {
                    return;
                };
                let Some(name) = dropdown.selected_label() else {
                    return;
                };
                if let Err(err) = preview_theme(editor, name) {
                    editor.set_error(err.to_string());
                    self.form = Some(form);
                    return;
                }
                form.undo_preview(editor);
                let theme = self.files.config.theme.clone();
                self.save(editor, |file| part.set(file, theme.as_ref(), name));
            }
            Purpose::Command => {
                let Control::Input(input) = &mut form.control else {
                    return;
                };
                match read_command(input.text()) {
                    Ok(command) => self.choose_mode(vec![command], editor),
                    Err(err) => {
                        input.error = Some(err);
                        self.form = Some(form);
                    }
                }
            }
            Purpose::Mode(commands) => {
                let Control::Dropdown(dropdown) = &form.control else {
                    return;
                };
                let mode = dropdown
                    .selected()
                    .map_or(Mode::Normal, |index| rows::MODES[index]);
                let binding = Binding {
                    mode,
                    keys: Vec::new(),
                    commands: commands.clone(),
                };
                self.capture(binding, false, editor);
            }
            Purpose::Keys { binding, replaces } => {
                let Control::Capture(capture) = &form.control else {
                    return;
                };
                let new = Binding {
                    keys: capture.keys().to_vec(),
                    ..binding.clone()
                };
                self.save(editor, |file| {
                    if *replaces && new.keys != binding.keys {
                        editing::unbind(file, binding.mode, &binding.keys)?;
                    }
                    editing::bind(file, &new)
                });
            }
            Purpose::Part(language, part) => {
                let Control::Dropdown(dropdown) = &form.control else {
                    return;
                };
                let Some(index) = dropdown.selected() else {
                    return;
                };
                self.choose_part(language, *part, index, editor);
            }
        }
    }

    fn choose_part(
        &mut self,
        language: &'static Language,
        part: Part,
        index: usize,
        editor: &mut Editor,
    ) {
        let config = &self.files.languages;
        let mut choices = Choices::current(language, config, &language_setup::is_there);
        match part {
            Part::Server => choices.server = language.servers.get(index),
            // The first one is to use none.
            Part::Linter => {
                choices.linter = index.checked_sub(1).and_then(|i| language.linters.get(i));
            }
            Part::Formatter => choices.formatter = language.formatters.get(index),
            Part::Support | Part::FormatOnSave => {}
        }
        let missing = choices.missing_tools(&language_setup::is_there);
        match language_setup::can_install(&missing) {
            Ok(()) => {
                language_setup::set_up(editor, language, choices, self.scope.languages_file());
            }
            Err(reason) => editor.set_error(reason),
        }
    }

    fn handle_mouse(&mut self, event: MouseEvent, cx: &mut Context) {
        let rows = match event.kind {
            MouseEventKind::ScrollDown => 3,
            MouseEventKind::ScrollUp => -3,
            MouseEventKind::Down(MouseButton::Left) if self.form.is_none() => {
                if let Some(page) = self.layout.page_at(event.column, event.row) {
                    self.show_page(page, cx.editor);
                } else if let Some(line) = self.layout.row_at(event.column, event.row) {
                    let index = self.list.scroll + line;
                    if self.rows.get(index).is_some_and(|row| !row.is_heading()) {
                        self.list.selected = index;
                        self.activate(cx);
                    }
                }
                return;
            }
            _ => return,
        };
        if self.form.is_none() {
            self.move_by(rows);
        }
    }

    fn paste(&mut self, text: &str, editor: &mut Editor) {
        if let Some(form) = &mut self.form {
            let outcome = form.control.paste(text);
            self.finish_form_step(outcome, editor);
        } else if self.search.is_typing {
            self.search
                .input
                .insert(text.lines().next().unwrap_or_default());
            self.update_search();
        }
    }
}

impl Form {
    fn undo_preview(&self, editor: &mut Editor) {
        match &self.purpose {
            Purpose::Setting(_) => {
                let event = ConfigEvent::Update(self.before.clone());
                editor.config_events.0.send(event).ok();
            }
            Purpose::Theme(_) => {
                if let Err(err) = editor.unset_theme_preview() {
                    editor.set_error(err.to_string());
                }
            }
            _ => {}
        }
    }
}

/// Settings that are only read together with the config files.
fn needs_refresh(setting: &Setting) -> bool {
    setting.section() == Some("workspace-trust")
        || ["lsp.enable", "true-color", "editor-config"].contains(&setting.name)
}

fn preview_theme(editor: &mut Editor, name: &str) -> anyhow::Result<()> {
    let theme = editor.theme_loader.load(name)?;
    let true_color = editor.config().true_color || crate::true_color();
    anyhow::ensure!(
        true_color || theme.is_16_color(),
        "This terminal can't show the colors of {name}"
    );
    editor.set_theme_preview(theme)
}

fn read_command(text: &str) -> Result<MappableCommand, String> {
    text.trim()
        .parse()
        .map_err(|err: anyhow::Error| err.to_string())
}

/// The name of the installation that a row can show or cancel.
fn job_name(row: &Row) -> Option<String> {
    match &row.target {
        Target::Language(language) | Target::Part(language, Part::Support) => {
            Some(language.name.clone())
        }
        Target::Tool(tool) => Some(tool.clone()),
        Target::UpdateTools(_) => Some(row.label.clone()),
        _ => None,
    }
}

fn position<T: PartialEq>(options: &[T], option: Option<&T>) -> Option<usize> {
    options.iter().position(|other| Some(other) == option)
}

fn server_item(option: &ServerOption) -> Item {
    let tools: Vec<_> = option.tools().collect();
    let about = ToolList::get()
        .tool(&option.tool)
        .map(|tool| tool.about.as_str());
    let about = if option.help.is_empty() {
        about.unwrap_or_default()
    } else {
        &option.help
    };
    Item::new(option.name(), item_help(about, &tools))
}

fn formatter_item(option: &FormatterOption) -> Item {
    let tool = option.tool.as_deref();
    let about = tool.and_then(|tool| ToolList::get().tool(tool));
    let about = about.map_or("Uses the language server", |tool| &tool.about);
    let tools: Vec<_> = tool.into_iter().collect();
    Item::new(&option.name, item_help(about, &tools))
}

/// Says what a tool does and why it can't be used here.
fn item_help(about: &str, tools: &[&str]) -> String {
    match language_setup::can_install(tools) {
        Ok(()) => about.to_owned(),
        Err(reason) => format!("{about}. {reason}"),
    }
}

fn close() -> Callback {
    Box::new(|compositor: &mut Compositor, _| {
        compositor.remove(ID);
    })
}

impl Component for Settings {
    fn handle_event(&mut self, event: &Event, cx: &mut Context) -> EventResult {
        match event {
            Event::Key(key) => EventResult::Consumed(self.handle_key(*key, cx)),
            Event::Mouse(event) => {
                self.handle_mouse(*event, cx);
                EventResult::Consumed(None)
            }
            Event::Paste(text) => {
                self.paste(text, cx.editor);
                EventResult::Consumed(None)
            }
            _ => EventResult::Ignored(None),
        }
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        // An installation ends without an event for this component.
        if self.generation != install::generation() {
            self.reload(cx.editor);
        }
        self.draw(area, surface, &cx.editor.theme);
    }

    fn cursor(&self, _area: Rect, editor: &Editor) -> (Option<nelix_core::Position>, CursorKind) {
        match self.layout.cursor {
            Some((column, row)) => (
                Some(nelix_core::Position::new(row.into(), column.into())),
                editor.config().cursor_shape.from_mode(Mode::Insert),
            ),
            None => (None, CursorKind::Hidden),
        }
    }

    fn id(&self) -> Option<&'static str> {
        Some(ID)
    }
}
