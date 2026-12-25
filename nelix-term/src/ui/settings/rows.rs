//! What is on each page of the settings menu.

use std::{cell::RefCell, collections::HashMap};

use nelix_loader::config_file::keys;
use nelix_tools::{Language, List, Store};
use nelix_view::{
    document::Mode,
    editor::{
        Config as EditorConfig,
        settings::{Category, Kind, SETTINGS, Setting},
    },
};

use super::{
    files::{Files, Scope, ThemePart, setting_steps},
    value::show,
};
use crate::{
    commands::MappableCommand,
    keymap::{
        self,
        editing::{self, Binding},
    },
    language_setup::{self, Choices, Status, install},
};

#[derive(Debug, Clone, Copy)]
pub enum Page {
    Category(Category),
    Keys,
    /// A page below the one for languages.
    Language(&'static Language),
    Tools,
}

/// The pages that are always listed.
pub const PAGES: [Page; 8] = [
    Page::Category(Category::Appearance),
    Page::Category(Category::Editing),
    Page::Category(Category::Files),
    Page::Category(Category::Search),
    Page::Category(Category::Interface),
    Page::Category(Category::Languages),
    Page::Keys,
    Page::Category(Category::Advanced),
];

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Self::Category(category) => match category {
                Category::Appearance => "Appearance",
                Category::Editing => "Editing",
                Category::Files => "Files",
                Category::Search => "Search",
                Category::Interface => "Interface",
                Category::Languages => "Languages",
                Category::Advanced => "Advanced",
            },
            Self::Keys => "Key bindings",
            Self::Language(language) => &language.name,
            Self::Tools => "Installed tools",
        }
    }
}

/// A part of a language that can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Support,
    Server,
    Linter,
    Formatter,
    FormatOnSave,
}

/// What a row is about.
#[derive(Debug, Clone)]
pub enum Target {
    Heading,
    Setting(&'static Setting),
    Theme(ThemePart),
    Binding(Binding),
    /// A default binding that the config switches off.
    SwitchedOff(Binding),
    /// A command that has no keys.
    Unbound(MappableCommand),
    /// A `:` command that the user has to type.
    NewCommand,
    Language(&'static Language),
    Part(&'static Language, Part),
    /// A language that has to be set up in `languages.toml`.
    ByHand,
    Tools,
    UpdateTools(Vec<String>),
    Tool(String),
}

#[derive(Debug, Clone)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub help: String,
    /// Whether it differs from the default.
    pub is_changed: bool,
    pub target: Target,
}

impl Row {
    fn new(target: Target, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            help: String::new(),
            is_changed: false,
            target,
        }
    }

    fn with_help(self, help: impl Into<String>) -> Self {
        Self {
            help: help.into(),
            ..self
        }
    }

    fn heading(label: impl Into<String>) -> Self {
        Self::new(Target::Heading, label, "")
    }

    pub fn is_heading(&self) -> bool {
        matches!(self.target, Target::Heading)
    }

    /// Whether every word is somewhere in the row.
    fn matches(&self, words: &[String]) -> bool {
        let text = format!("{} {} {}", self.label, self.value, self.help).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

/// Looks up each command only once, since there are hundreds of languages.
#[derive(Default)]
struct Commands(RefCell<HashMap<String, bool>>);

impl Commands {
    fn is_there(&self, command: &str) -> bool {
        if let Some(is_there) = self.0.borrow().get(command) {
            return *is_there;
        }
        let is_there = language_setup::is_there(command);
        self.0.borrow_mut().insert(command.to_owned(), is_there);
        is_there
    }
}

/// The rows of a page. `config` has the settings that are in use now.
pub fn rows(page: Page, files: &Files, config: &EditorConfig) -> Vec<Row> {
    let commands = Commands::default();
    let is_there = |command: &str| commands.is_there(command);
    match page {
        Page::Category(Category::Languages) => {
            let mut rows = languages(files, &is_there);
            rows.push(Row::heading("Settings for all languages"));
            rows.extend(settings(Category::Languages, files, config));
            rows.push(Row::heading("Languages to set up by hand"));
            rows.extend(other_languages(files, &is_there));
            rows
        }
        Page::Category(category) => {
            let mut rows = Vec::new();
            if category == Category::Appearance {
                rows.extend(themes(files));
            }
            rows.extend(settings(category, files, config));
            rows
        }
        Page::Keys => bindings(files),
        Page::Language(language) => parts(language, files, &is_there),
        Page::Tools => tools(),
    }
}

/// The rows of all pages, for the search.
pub fn all_rows(files: &Files, config: &EditorConfig) -> Vec<(Page, Vec<Row>)> {
    let pages = PAGES.iter();
    pages
        .map(|page| (*page, rows(*page, files, config)))
        .collect()
}

pub fn search(pages: &[(Page, Vec<Row>)], text: &str) -> Vec<Row> {
    let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
    let mut found = Vec::new();
    for (page, rows) in pages {
        let rows = rows.iter().filter(|row| !row.is_heading());
        let mut rows = rows.filter(|row| row.matches(&words)).peekable();
        if rows.peek().is_some() {
            found.push(Row::heading(page.name()));
            found.extend(rows.cloned());
        }
    }
    found
}

/// Makes a name such as `lsp.auto-signature-help` easier to read.
fn setting_label(setting: &Setting) -> String {
    let words = |text: &str| {
        let text = match text {
            "lsp" => return "Language servers".to_owned(),
            text => text.replace('-', " ").replace("lsp", "language server"),
        };
        let mut letters = text.chars();
        let first = letters.next().map(|letter| letter.to_uppercase());
        first.into_iter().flatten().chain(letters).collect()
    };
    let parts: Vec<String> = setting.name.split('.').map(words).collect();
    parts.join(": ")
}

fn settings(category: Category, files: &Files, config: &EditorConfig) -> Vec<Row> {
    let defaults = EditorConfig::default();
    let settings = SETTINGS.iter().filter(|s| s.category == category);
    settings
        .map(|setting| {
            let value = config.setting(setting.name).unwrap_or_default();
            let default = defaults.setting(setting.name).unwrap_or_default();
            let mut help = format!("{}. `{}`", setting.help, setting.name);
            if value != default {
                help.push_str(&format!(". Default: {}", show(&default)));
            }
            if files.is_set(Scope::Workspace, &setting_steps(setting)) {
                help.push_str(". This workspace sets it");
            }
            Row {
                is_changed: value != default,
                ..Row::new(
                    Target::Setting(setting),
                    setting_label(setting),
                    show(&value),
                )
                .with_help(help)
            }
        })
        .collect()
}

fn themes(files: &Files) -> impl Iterator<Item = Row> {
    let theme = files.config.theme.as_ref();
    ThemePart::ALL.into_iter().map(move |part| {
        let name = part.name(theme);
        let (help, missing) = match part {
            ThemePart::Both => ("The colors of the editor", "Follows the terminal"),
            ThemePart::Light => (
                "The colors to use while the terminal is in light mode, if it tells Nelix",
                "The same",
            ),
            ThemePart::Dark => (
                "The colors to use while the terminal is in dark mode, if it tells Nelix",
                "The same",
            ),
        };
        Row {
            is_changed: theme.is_some() && name.is_some(),
            ..Row::new(Target::Theme(part), part.label(), name.unwrap_or(missing)).with_help(help)
        }
    })
}

pub const MODES: [Mode; 3] = [Mode::Normal, Mode::Select, Mode::Insert];

pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "Normal mode",
        Mode::Select => "Select mode",
        Mode::Insert => "Insert mode",
    }
}

fn bindings(files: &Files) -> Vec<Row> {
    let defaults = keymap::default();
    let mut rows = vec![
        Row::new(Target::NewCommand, "Bind a : command", "").with_help(
            "Type a command such as `:write` or `:open ~/notes.md`, and choose its keys",
        ),
    ];
    let mut bound = Vec::new();
    let mut switched_off = Vec::new();
    for mode in MODES {
        let Some(keymap) = files.config.keys.get(&mode) else {
            continue;
        };
        rows.push(Row::heading(mode_name(mode)));
        let default = &defaults[&mode];
        for binding in editing::bindings(mode, keymap) {
            let old = default.search(&binding.keys);
            let old = old.map(|old| editing::bindings(mode, old));
            let is_default = old.is_some_and(
                |old| matches!(old.as_slice(), [old] if old.commands == binding.commands),
            );
            bound.extend(binding.commands.iter().map(|c| c.name().to_owned()));
            let label = editing::keys_text(&binding.keys);
            rows.push(Row {
                is_changed: !is_default,
                ..Row::new(Target::Binding(binding.clone()), label, binding.text())
                    .with_help(format!("{}. {}", binding.doc(), mode_name(mode)))
            });
        }
        for binding in editing::bindings(mode, default) {
            let now = keymap.search(&binding.keys);
            if now.is_none_or(|now| editing::bindings(mode, now).is_empty()) {
                switched_off.push(binding);
            }
        }
    }
    if !switched_off.is_empty() {
        rows.push(Row::heading("Switched off"));
    }
    for binding in switched_off {
        let label = editing::keys_text(&binding.keys);
        let help = format!("{}: {}", mode_name(binding.mode), binding.doc());
        rows.push(Row {
            is_changed: true,
            ..Row::new(
                Target::SwitchedOff(binding.clone()),
                label,
                format!("Nothing, instead of {}", binding.text()),
            )
            .with_help(help)
        });
    }
    rows.push(Row::heading("Commands without keys"));
    for command in MappableCommand::STATIC_COMMAND_LIST {
        let name = command.name();
        if name != "no_op" && !bound.iter().any(|bound| bound == name) {
            rows.push(
                Row::new(Target::Unbound(command.clone()), name, "").with_help(command.doc()),
            );
        }
    }
    rows
}

/// The languages that Nelix can set up, and the tools for them.
fn languages(files: &Files, is_there: language_setup::IsThere) -> Vec<Row> {
    let mut rows = Vec::new();
    for language in &List::get().languages {
        let status = language_setup::status(language, &files.languages, is_there);
        let (value, help) = match status {
            Status::On { server } => {
                let server = language
                    .servers
                    .iter()
                    .find(|option| option.server == server)
                    .map_or(server.as_str(), |option| option.name())
                    .to_owned();
                (
                    format!("On, with {server}"),
                    "Choose the tools for it, or turn it off".to_owned(),
                )
            }
            Status::Off => {
                let tools = Choices::recommended(language).missing_tools(is_there);
                let tools = language_setup::describe_download(&tools);
                ("Off".to_owned(), format!("Installs {tools}"))
            }
            Status::Unavailable(reason) => ("Not available yet".to_owned(), reason),
        };
        rows.push(Row::new(Target::Language(language), &language.name, value).with_help(help));
    }

    let installed = Store::open().installed();
    let outdated = outdated_tools(&installed);
    if !outdated.is_empty() {
        let help = "This version of Nelix comes with newer versions of tools that you use";
        let value = outdated.join(", ");
        rows.push(Row::new(Target::UpdateTools(outdated), "Update tools", value).with_help(help));
    }
    rows.push(
        Row::new(
            Target::Tools,
            "Installed tools",
            installed.len().to_string(),
        )
        .with_help("Update tools, remove them, and see how much space they take"),
    );
    rows
}

type Installed = std::collections::BTreeMap<String, nelix_tools::Installed>;

fn outdated_tools(installed: &Installed) -> Vec<String> {
    let installed = installed.iter().filter(|(name, installed)| {
        let tool = List::get().tool(name);
        tool.is_some_and(|tool| tool.version != installed.version)
    });
    installed.map(|(name, _)| name.clone()).collect()
}

fn tools() -> Vec<Row> {
    let store = Store::open();
    let installed = store.installed();
    let mut rows = Vec::new();
    let outdated = outdated_tools(&installed);
    if !outdated.is_empty() {
        let value = outdated.join(", ");
        rows.push(Row::new(
            Target::UpdateTools(outdated),
            "Update tools",
            value,
        ));
    }
    for (name, versions) in &installed {
        let tool = List::get().tool(name);
        let mut value = format!(
            "{}, {}",
            versions.version,
            install::format_size(store.size(name))
        );
        if let Some(tool) = tool.filter(|tool| tool.version != versions.version) {
            value.push_str(&format!(", update to {}", tool.version));
        }
        let mut help = tool.map_or_else(String::new, |tool| {
            format!(
                "{}. License: {}. {}",
                tool.about, tool.license, tool.homepage
            )
        });
        if let Some(previous) = &versions.previous {
            help.push_str(&format!(". You can go back to {previous}"));
        }
        rows.push(Row::new(Target::Tool(name.clone()), name, value).with_help(help));
    }
    rows.push(Row::heading(format!(
        "All tools take {} in {}",
        install::format_size(store.total_size()),
        store.dir().display()
    )));
    rows
}

fn parts(
    language: &'static Language,
    files: &Files,
    is_there: language_setup::IsThere,
) -> Vec<Row> {
    let choices = Choices::current(language, &files.languages, is_there);
    let row = |part, label: &str, value: &str, help: &str| {
        Row::new(Target::Part(language, part), label, value).with_help(help)
    };
    let status = language_setup::status(language, &files.languages, is_there);
    let is_on = matches!(status, Status::On { .. });
    let mut rows = vec![row(
        Part::Support,
        "Language support",
        if is_on { "On" } else { "Off" },
        "Turning it off removes the tools that no other language uses",
    )];
    if !is_on {
        return rows;
    }
    let server = match (choices.server, &status) {
        (Some(option), _) => option.name(),
        (None, Status::On { server }) => server,
        (None, _) => "None",
    };
    rows.push(row(
        Part::Server,
        "Language server",
        server,
        "Finds mistakes, completes code and knows where things are defined",
    ));
    if !language.linters.is_empty() {
        rows.push(row(
            Part::Linter,
            "Linter",
            choices.linter.map_or("None", |option| option.name()),
            "Finds more mistakes and points out bad style",
        ));
    }
    if !language.formatters.is_empty() {
        rows.push(row(
            Part::Formatter,
            "Formatter",
            choices.formatter.map_or("Your own", |option| &option.name),
            "Lays out the code when you format it",
        ));
    }
    let formats = language_setup::formats_on_save(language, &files.languages);
    rows.push(row(
        Part::FormatOnSave,
        "Format when saving",
        if formats { "On" } else { "Off" },
        "Needs the setting for all languages too, which is on unless you changed it",
    ));
    rows
}

fn other_languages(files: &Files, is_there: language_setup::IsThere) -> Vec<Row> {
    let config = &files.languages;
    let languages = config.language.iter();
    let languages = languages.filter(|l| List::get().language(&l.language_id).is_none());
    let mut rows: Vec<_> = languages
        .map(|language| {
            let id = language.language_id.as_str();
            let server = language.language_servers.iter().find(|server| {
                let server = config.language_server.get(&server.name);
                server.is_some_and(|server| is_there(&server.command))
            });
            let (value, help) = match (server, language.language_servers.first()) {
                (Some(server), _) => (format!("On, with {}", server.name), "It is set up".into()),
                (None, None) => (
                    "Colors only".into(),
                    "Nelix knows no language server for it. The book explains how to add one"
                        .into(),
                ),
                (None, Some(server)) => (
                    "Needs your setup".into(),
                    format!("Install {} yourself. The book explains how", server.name),
                ),
            };
            Row::new(Target::ByHand, id, value).with_help(help)
        })
        .collect();
    rows.sort_by(|a, b| a.label.cmp(&b.label));
    rows
}

/// Whether a file has something about the row that can be reset.
pub fn is_in_file(target: &Target, files: &Files, scope: Scope) -> bool {
    match target {
        Target::Setting(setting) => files.is_set(scope, &setting_steps(setting)),
        Target::Theme(_) => files.is_set(scope, &keys("theme")),
        Target::Binding(binding) | Target::SwitchedOff(binding) => files
            .get(scope)
            .is_some_and(|file| editing::is_in_file(file, binding.mode, &binding.keys)),
        _ => false,
    }
}

/// Whether the row is changed with one press, without a choice.
pub fn is_switch(target: &Target) -> bool {
    match target {
        Target::Setting(setting) => setting.kind == Kind::Bool,
        Target::Part(_, part) => matches!(part, Part::Support | Part::FormatOnSave),
        _ => false,
    }
}
