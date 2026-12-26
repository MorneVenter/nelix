//! The tables of `book/src/keymap.md`, made from the default keymap.

use std::collections::HashSet;

use nelix_term::keymap::{KeyTrie, KeyTrieNode, MappableCommand};
use nelix_view::{
    document::Mode,
    input::KeyEvent,
    keyboard::{KeyCode, KeyModifiers},
};

use super::{md_anchor, md_mono, md_table_heading, md_table_row};
use crate::DynError;

/// How the page groups the keys of normal mode that run a command by themselves. The rows are in
/// this order. A key that isn't here makes `docgen` fail, so that none is forgotten.
const NORMAL_SECTIONS: &[(&str, &[&str])] = &[
    (
        "movement",
        &[
            "move_char_left",
            "move_visual_line_down",
            "move_visual_line_up",
            "move_char_right",
            "move_next_word_start",
            "move_next_word_end",
            "move_prev_word_start",
            "move_next_long_word_start",
            "move_next_long_word_end",
            "move_prev_long_word_start",
            "find_next_char",
            "find_prev_char",
            "find_till_char",
            "till_prev_char",
            "repeat_last_motion",
            "goto_line_start",
            "goto_line_end",
            "goto_line",
            "page_cursor_half_down",
            "page_cursor_half_up",
            "page_down",
            "page_up",
            "jump_backward",
            "jump_forward",
            "save_selection",
        ],
    ),
    (
        "changes",
        &[
            "insert_mode",
            "append_mode",
            "insert_at_line_start",
            "insert_at_line_end",
            "open_below",
            "open_above",
            "delete_selection",
            "delete_selection_noyank",
            "change_selection",
            "change_selection_noyank",
            "replace",
            "replace_with_yanked",
            "yank",
            "paste_after",
            "paste_before",
            "select_register",
            "undo",
            "redo",
            "earlier",
            "later",
            "indent",
            "unindent",
            "format_selections",
            "join_selections",
            "join_selections_space",
            "move_lines_down",
            "move_lines_up",
            "toggle_comments",
            "switch_case",
            "switch_to_lowercase",
            "switch_to_uppercase",
            "increment",
            "decrement",
            "record_macro",
            "replay_macro",
        ],
    ),
    (
        "selections",
        &[
            "extend_line_below",
            "extend_to_line_bounds",
            "shrink_to_line_bounds",
            "select_all",
            "collapse_selection",
            "flip_selections",
            "ensure_selections_forward",
            "trim_selections",
            "copy_selection_on_next_line",
            "copy_selection_on_prev_line",
            "select_regex",
            "split_selection",
            "split_selection_on_newline",
            "keep_selections",
            "remove_selections",
            "keep_primary_selection",
            "remove_primary_selection",
            "rotate_selections_forward",
            "rotate_selections_backward",
            "rotate_selection_contents_forward",
            "rotate_selection_contents_backward",
            "align_selections",
            "merge_selections",
            "merge_consecutive_selections",
        ],
    ),
    (
        "syntax",
        &[
            "expand_selection",
            "shrink_selection",
            "select_next_sibling",
            "select_prev_sibling",
            "select_all_siblings",
            "select_all_children",
            "move_parent_node_end",
            "move_parent_node_start",
        ],
    ),
    (
        "search",
        &[
            "search",
            "rsearch",
            "search_next",
            "search_prev",
            "search_selection_detect_word_boundaries",
            "search_selection",
        ],
    ),
    (
        "shell",
        &[
            "shell_pipe",
            "shell_pipe_to",
            "shell_insert_output",
            "shell_append_output",
            "shell_keep_pipe",
            "suspend",
        ],
    ),
    ("modes", &["select_mode", "command_mode", "normal_mode"]),
];

/// The keys of normal mode that open a menu of more keys, with the name of their table.
const MENUS: &[(&str, &str)] = &[
    ("g", "goto"),
    ("m", "match"),
    ("]", "next"),
    ("[", "previous"),
    ("z", "view"),
    ("C-w", "window"),
    ("space", "space"),
];

/// The menus in the `Space` menu that have a table of their own.
const SPACE_MENUS: &[(&str, &str)] = &[("g", "git"), ("G", "debug")];

/// Commands that only a language server can answer.
const NEEDS_SERVER: &[&str] = &[
    "code_action",
    "diagnostics_picker",
    "format_selections",
    "goto_declaration",
    "goto_definition",
    "goto_first_diag",
    "goto_implementation",
    "goto_last_diag",
    "goto_next_diag",
    "goto_prev_diag",
    "goto_reference",
    "goto_type_definition",
    "hover",
    "rename_symbol",
    "select_references_to_symbol_under_cursor",
    "workspace_diagnostics_picker",
];

/// Commands that need the syntax tree of the file.
const NEEDS_SYNTAX: &[&str] = &[
    "expand_selection",
    "goto_next_class",
    "goto_next_comment",
    "goto_next_entry",
    "goto_next_function",
    "goto_next_parameter",
    "goto_next_test",
    "goto_next_xml_element",
    "goto_prev_class",
    "goto_prev_comment",
    "goto_prev_entry",
    "goto_prev_function",
    "goto_prev_parameter",
    "goto_prev_test",
    "goto_prev_xml_element",
    "move_parent_node_end",
    "move_parent_node_start",
    "select_all_children",
    "select_all_siblings",
    "select_next_sibling",
    "select_prev_sibling",
    "shrink_selection",
];

/// Commands that work with either of them.
const NEEDS_EITHER: &[&str] = &[
    "lsp_or_syntax_symbol_picker",
    "lsp_or_syntax_workspace_symbol_picker",
];

pub fn keys() -> Result<String, DynError> {
    let keymap = nelix_term::keymap::default();
    let node = |mode| {
        let keys: &KeyTrie = &keymap[&mode];
        keys.node().expect("a mode is a table of keys")
    };
    let normal = node(Mode::Normal);
    let mut md = String::new();

    let mut rows = commands(normal, &[]);
    for (section, names) in NORMAL_SECTIONS {
        let mut table = Vec::new();
        for name in *names {
            let index = rows
                .iter()
                .position(|row| row.command.name() == *name)
                .ok_or_else(|| format!("no key of normal mode runs `{name}`"))?;
            table.push(rows.remove(index));
        }
        md.push_str(&md_anchor(section, &key_table(&table)));
    }
    if let Some(row) = rows.first() {
        let name = row.command.name();
        return Err(format!("add `{name}` to a section in docgen/keys.rs").into());
    }

    let mut menus: HashSet<_> = MENUS.iter().map(|(key, _)| *key).collect();
    // `Z` is `z` that stays open.
    menus.insert("Z");
    for (key, trie) in normal.iter() {
        let KeyTrie::Node(menu) = trie else {
            continue;
        };
        let name = key.to_string();
        if !menus.contains(name.as_str()) {
            return Err(format!("add the menu of `{name}` to docgen/keys.rs").into());
        }
        if let Some((_, anchor)) = MENUS.iter().find(|(key, _)| *key == name) {
            md.push_str(&md_anchor(anchor, &key_table(&all_commands(menu, &[*key]))));
        }
        if name == "space" {
            for (submenu, anchor) in SPACE_MENUS {
                let submenu: KeyEvent = submenu.parse()?;
                let Some(KeyTrie::Node(menu)) = menu.get(&submenu) else {
                    return Err(format!("there is no {anchor} menu on `Space {submenu}`").into());
                };
                let table = key_table(&all_commands(menu, &[*key, submenu]));
                md.push_str(&md_anchor(anchor, &table));
            }
        }
    }

    let select: Vec<_> = all_commands(node(Mode::Select), &[])
        .into_iter()
        .filter(|row| {
            let same = row.keys.iter().all(|keys| {
                let normal = keymap[&Mode::Normal].search(keys);
                matches!(normal, Some(KeyTrie::MappableCommand(command)) if command == &row.command)
            });
            !same
        })
        .collect();
    md.push_str(&md_anchor("select", &key_table(&select)));
    md.push_str(&md_anchor(
        "insert",
        &key_table(&all_commands(node(Mode::Insert), &[])),
    ));
    Ok(md)
}

/// A command with all the keys in one table that run it.
struct Row {
    command: MappableCommand,
    keys: Vec<Vec<KeyEvent>>,
}

/// The commands directly in a menu, which is reached with the keys in `prefix`.
fn commands(menu: &KeyTrieNode, prefix: &[KeyEvent]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (key, trie) in menu.iter() {
        let KeyTrie::MappableCommand(command) = trie else {
            continue;
        };
        let keys = [prefix, &[*key]].concat();
        match rows.iter_mut().find(|row| &row.command == command) {
            Some(row) => row.keys.push(keys),
            None => rows.push(Row {
                command: command.clone(),
                keys: vec![keys],
            }),
        }
    }
    rows
}

/// Like [`commands`], with the ones in the menus inside it. `Space w` repeats `Ctrl-w`, and the
/// git and debug menus have a table of their own.
fn all_commands(menu: &KeyTrieNode, prefix: &[KeyEvent]) -> Vec<Row> {
    let mut rows = commands(menu, prefix);
    for (key, trie) in menu.iter() {
        let keys = [prefix, &[*key]].concat();
        let is_elsewhere = matches!(
            key_sequence(&keys).as_str(),
            "Space w" | "Space g" | "Space G"
        );
        if let KeyTrie::Node(menu) = trie
            && !is_elsewhere
        {
            rows.extend(all_commands(menu, &keys));
        }
    }
    rows
}

fn key_table(rows: &[Row]) -> String {
    let mut table = md_table_heading(&["Keys", "What it does", "Command"].map(String::from));
    for Row { command, keys } in rows {
        let keys: Vec<_> = keys
            .iter()
            .map(|keys| md_keys(&key_sequence(keys)))
            .collect();
        let name = command.name();
        let needs = if NEEDS_SERVER.contains(&name) {
            " (**LSP**)"
        } else if NEEDS_SYNTAX.contains(&name) {
            " (**TS**)"
        } else if NEEDS_EITHER.contains(&name) {
            " (**LSP** or **TS**)"
        } else {
            ""
        };
        table.push_str(&md_table_row(&[
            keys.join(", "),
            format!("{}{needs}", command.doc()),
            md_mono(name),
        ]));
    }
    table
}

/// Formats keys as code in a table cell.
pub fn md_keys(keys: &str) -> String {
    // A code span needs more backticks around it than it has inside.
    let keys = keys.replace('|', "\\|");
    if keys.contains('`') {
        format!("`` {keys} ``")
    } else {
        md_mono(&keys)
    }
}

/// Writes keys the way the book does: `gd`, `Ctrl-w v`, `Space f`.
pub fn key_sequence(keys: &[KeyEvent]) -> String {
    let names: Vec<_> = keys.iter().map(key_name).collect();
    let is_plain = names.iter().all(|name| name.chars().count() == 1);
    names.join(if is_plain { "" } else { " " })
}

fn key_name(key: &KeyEvent) -> String {
    let mut name = String::new();
    for (modifier, prefix) in [
        (KeyModifiers::CONTROL, "Ctrl-"),
        (KeyModifiers::ALT, "Alt-"),
        (KeyModifiers::SHIFT, "Shift-"),
    ] {
        if key.modifiers.contains(modifier) {
            name += prefix;
        }
    }
    name += &match key.code {
        KeyCode::Char(' ') => "Space".to_owned(),
        KeyCode::Char(char) => char.to_string(),
        KeyCode::Esc => "Esc".to_owned(),
        KeyCode::Enter => "Enter".to_owned(),
        KeyCode::Delete => "Delete".to_owned(),
        KeyCode::PageUp => "PageUp".to_owned(),
        KeyCode::PageDown => "PageDown".to_owned(),
        code => {
            let name = KeyEvent {
                code,
                modifiers: KeyModifiers::NONE,
            }
            .to_string();
            let mut chars = name.chars();
            let first = chars.next().map(|first| first.to_ascii_uppercase());
            first.into_iter().chain(chars).collect()
        }
    };
    name
}
