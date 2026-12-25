use crate::DynError;
use crate::helpers;
use crate::path;

use nelix_term::commands::MappableCommand;
use nelix_term::commands::TYPABLE_COMMAND_LIST;
use nelix_term::health::TsFeature;
use nelix_tools::List;
use nelix_view::document::Mode;
use nelix_view::editor::settings::{Choice, Kind, SETTINGS, STATUSLINE_ELEMENTS};

use std::collections::HashSet;
use std::fs;

pub const TYPABLE_COMMANDS_MD_OUTPUT: &str = "typable-cmd.md";
pub const STATIC_COMMANDS_MD_OUTPUT: &str = "static-cmd.md";
pub const LANG_SUPPORT_MD_OUTPUT: &str = "lang-support.md";
pub const LANG_SETUP_MD_OUTPUT: &str = "lang-setup.md";
pub const SETTINGS_MD_OUTPUT: &str = "settings.md";

fn md_table_heading(cols: &[String]) -> String {
    let mut header = String::new();
    header += &md_table_row(cols);
    header += &md_table_row(&vec!["---".to_string(); cols.len()]);
    header
}

fn md_table_row(cols: &[String]) -> String {
    format!("| {} |\n", cols.join(" | "))
}

fn md_mono(s: &str) -> String {
    format!("`{}`", s)
}

pub fn typable_commands() -> Result<String, DynError> {
    let mut md = String::new();
    md.push_str(&md_table_heading(&[
        "Name".to_owned(),
        "Description".to_owned(),
    ]));

    // escape | so it doesn't get rendered as a column separator
    let cmdify = |s: &str| format!("`:{}`", s.replace('|', "\\|"));

    for cmd in TYPABLE_COMMAND_LIST {
        let names = std::iter::once(&cmd.name)
            .chain(cmd.aliases.iter())
            .map(|a| cmdify(a))
            .collect::<Vec<_>>()
            .join(", ");

        let doc = cmd.doc.replace('\n', "<br>");

        md.push_str(&md_table_row(&[names.to_owned(), doc.to_owned()]));
    }

    Ok(md)
}

pub fn static_commands() -> Result<String, DynError> {
    let mut md = String::new();
    let keymap = nelix_term::keymap::default();
    let keymaps = [
        ("normal", keymap[&Mode::Normal].reverse_map()),
        ("select", keymap[&Mode::Select].reverse_map()),
        ("insert", keymap[&Mode::Insert].reverse_map()),
    ];

    md.push_str(&md_table_heading(&[
        "Name".to_owned(),
        "Description".to_owned(),
        "Default keybinds".to_owned(),
    ]));

    for cmd in MappableCommand::STATIC_COMMAND_LIST {
        let keymap_strings: Vec<_> = keymaps
            .iter()
            .map(|(mode, keymap)| {
                let bindings = keymap
                    .get(cmd.name())
                    .map(|bindings| {
                        let mut bind_strings: Vec<_> = bindings
                            .iter()
                            .map(|bind| {
                                let keys = &bind
                                    .iter()
                                    .map(|key| key.key_sequence_format())
                                    .collect::<String>()
                                    // escape | so it doesn't get rendered as a column separator
                                    .replace('|', "\\|");
                                format!("`` {} ``", keys)
                            })
                            .collect();
                        // sort for stable output. sorting by length puts simple
                        // keybindings first and groups similar keys together
                        bind_strings.sort_by_key(|s| (s.len(), s.to_owned()));
                        bind_strings.join(", ")
                    })
                    .unwrap_or_default();

                (mode, bindings)
            })
            .collect();

        let keymap_string = keymap_strings
            .iter()
            .filter(|(_, bindings)| !bindings.is_empty())
            .map(|(mode, bindings)| format!("{}: {}", mode, bindings))
            .collect::<Vec<_>>()
            .join(", ");

        md.push_str(&md_table_row(&[
            md_mono(cmd.name()),
            cmd.doc().to_owned(),
            keymap_string,
        ]));
    }

    Ok(md)
}

/// The languages that Nelix can set up, with their tools.
pub fn lang_setup() -> Result<String, DynError> {
    let list = List::get();
    let mut md = md_table_heading(
        &[
            "Language",
            "Language server",
            "Linter",
            "Formatter",
            "Install this first",
        ]
        .map(str::to_owned),
    );
    for language in &list.languages {
        let join = |names: Vec<&str>| names.join(", ");
        let programs = language.servers.iter().flat_map(|option| option.tools());
        let mut programs: Vec<_> = programs
            .filter_map(|tool| list.tool(tool))
            .flat_map(|tool| &tool.requires)
            .filter_map(|command| list.program(command))
            .map(|program| match program.min_version {
                Some(version) => format!("[{} {version}]({})", program.name, program.homepage),
                None => format!("[{}]({})", program.name, program.homepage),
            })
            .collect();
        programs.dedup();
        let formatter = if language.formatters.is_empty() {
            "The language server".to_owned()
        } else {
            join(
                language
                    .formatters
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect(),
            )
        };
        md.push_str(&md_table_row(&[
            language.name.clone(),
            join(language.servers.iter().map(|s| s.name()).collect()),
            join(language.linters.iter().map(|s| s.name()).collect()),
            formatter,
            programs.join(", "),
        ]));
    }
    Ok(md)
}

pub fn lang_features() -> Result<String, DynError> {
    let mut md = String::new();
    let ts_features = TsFeature::all();

    let mut cols = vec!["Language".to_owned()];
    cols.append(
        &mut ts_features
            .iter()
            .map(|t| t.long_title().to_string())
            .collect::<Vec<_>>(),
    );
    cols.push("Default language servers".to_owned());

    md.push_str(&md_table_heading(&cols));
    let config = nelix_core::config::default_lang_config();

    let mut langs = config
        .language
        .iter()
        .map(|l| l.language_id.clone())
        .collect::<Vec<_>>();
    langs.sort_unstable();

    let mut ts_features_to_langs = Vec::new();
    for &feat in ts_features {
        ts_features_to_langs.push((feat, helpers::ts_lang_support(feat)));
    }

    let mut row = Vec::new();
    for lang in langs {
        let lc = config
            .language
            .iter()
            .find(|l| l.language_id == lang)
            .unwrap(); // lang comes from config
        row.push(lc.language_id.clone());

        for (_feat, support_list) in &ts_features_to_langs {
            row.push(
                if support_list.contains(&lang) {
                    "✓"
                } else {
                    ""
                }
                .to_owned(),
            );
        }
        let mut seen_commands = HashSet::new();
        let mut commands = String::new();
        for ls_config in lc
            .language_servers
            .iter()
            .filter_map(|ls| config.language_server.get(&ls.name))
        {
            let command = &ls_config.command;
            if !seen_commands.insert(command) {
                continue;
            }

            if !commands.is_empty() {
                commands.push_str(", ");
            }

            commands.push_str(&md_mono(command));
        }
        row.push(commands);

        md.push_str(&md_table_row(&row));
        row.clear();
    }

    Ok(md)
}

/// The tables of `book/src/editor.md`, which includes each one by its anchor.
pub fn settings() -> Result<String, DynError> {
    let config = nelix_view::editor::Config::default();
    let mut md = String::new();

    for settings in SETTINGS.chunk_by(|a, b| a.section() == b.section()) {
        let section = settings[0].section();
        let mut table =
            md_table_heading(&["Key", "Description", "Values", "Default"].map(String::from));
        for setting in settings {
            let key = match section {
                Some(section) => &setting.name[section.len() + 1..],
                None => setting.name,
            };
            let default = match (setting.default_note, config.setting(setting.name)) {
                (Some(note), _) => note.to_owned(),
                (None, Some(value)) if !value.is_null() => {
                    md_mono(&toml::Value::try_from(value)?.to_string())
                }
                (None, _) => "Unset".to_owned(),
            };
            table.push_str(&md_table_row(
                &[
                    md_mono(key),
                    setting.help.to_owned(),
                    setting_values(&setting.kind),
                    default,
                ]
                .map(|cell| cell.replace('|', "\\|")),
            ));
        }
        md.push_str(&md_anchor(section.unwrap_or("editor"), &table));
    }

    let mut elements = md_table_heading(&["Key", "Description"].map(String::from));
    for element in STATUSLINE_ELEMENTS {
        elements.push_str(&md_table_row(&[
            md_mono(element.value),
            element.help.to_owned(),
        ]));
    }
    md.push_str(&md_anchor("statusline-elements", &elements));

    Ok(md)
}

/// Marks a part of a file so that a page can include it on its own.
fn md_anchor(name: &str, content: &str) -> String {
    format!("<!-- ANCHOR: {name} -->\n{content}<!-- ANCHOR_END: {name} -->\n\n")
}

/// Describes the values that a setting takes.
fn setting_values(kind: &Kind) -> String {
    match kind {
        Kind::Bool => "`true`, `false`".to_owned(),
        Kind::Integer { min, max } => match (min, max) {
            (Some(min), Some(max)) => format!("{min} to {max}"),
            (Some(min), None) => format!("{min} or more"),
            (None, Some(max)) => format!("{max} or less"),
            (None, None) => "A whole number".to_owned(),
        },
        Kind::Char => "A single character".to_owned(),
        Kind::Text => "Text".to_owned(),
        Kind::Choice(choices) => {
            let explained = choices.iter().any(|choice| !choice.help.is_empty());
            let choices = choices.iter().map(|Choice { value, help, .. }| {
                if help.is_empty() {
                    md_mono(value)
                } else {
                    format!("{}: {help}", md_mono(value))
                }
            });
            choices
                .collect::<Vec<_>>()
                .join(if explained { "<br>" } else { ", " })
        }
        Kind::List(Kind::Choice(choices)) if *choices == STATUSLINE_ELEMENTS => {
            "A list of the elements below".to_owned()
        }
        Kind::List(kind @ Kind::Choice(_)) => format!("A list of:<br>{}", setting_values(kind)),
        Kind::List(Kind::Text) => "A list of text values".to_owned(),
        Kind::List(kind @ Kind::Integer { .. }) => {
            format!("A list of numbers, each {}", setting_values(kind))
        }
        Kind::List(kind) => format!("A list of: {}", setting_values(kind)),
        Kind::Table(example) => format!("A table such as {}", md_mono(example)),
        // The book has a section with an example for a table that is too long to fit here.
        Kind::OrTable(kind, example) if example.len() > 120 => {
            format!("{}<br>or a table as shown below", setting_values(kind))
        }
        Kind::OrTable(kind, example) => format!(
            "{}<br>or a table such as {}",
            setting_values(kind),
            md_mono(example)
        ),
        Kind::Optional(kind) => setting_values(kind),
    }
}

pub fn write(filename: &str, data: &str) {
    let error = format!("Could not write to {}", filename);
    let path = path::book_gen().join(filename);
    fs::write(path, data).expect(&error);
}
