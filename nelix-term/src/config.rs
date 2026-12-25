pub mod saving;

use crate::keymap;
use crate::keymap::{KeyTrie, merge_keys};
use nelix_loader::{
    config_file::mistakes::{Lenient, Mistake},
    merge_toml_values,
    workspace_trust::{TrustQuery, WorkspaceTrust},
};
use nelix_view::{document::Mode, theme};
use serde::Deserialize;
use std::{collections::HashMap, path::Path};
use toml::Table;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub theme: Option<theme::Config>,
    pub keys: HashMap<Mode, KeyTrie>,
    pub editor: nelix_view::editor::Config,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigRaw {
    theme: Option<theme::Config>,
    #[serde(default, deserialize_with = "deserialize_mode_keymaps")]
    keys: Option<HashMap<Mode, KeyTrie>>,
    editor: Option<toml::Value>,
}

/// Errors on `[keys]` entries like `normal = "move_char_left"`: each mode must be a table of
/// key bindings.
fn deserialize_mode_keymaps<'de, D>(
    deserializer: D,
) -> Result<Option<HashMap<Mode, KeyTrie>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let keys = Option::<HashMap<Mode, KeyTrie>>::deserialize(deserializer)?;
    if let Some((mode, _)) = keys
        .iter()
        .flatten()
        .find(|(_, keys)| keys.node().is_none())
    {
        return Err(serde::de::Error::custom(format!(
            "`keys.{mode}` must be a table of key bindings"
        )));
    }
    Ok(keys)
}

impl Default for Config {
    fn default() -> Config {
        Config {
            theme: None,
            keys: keymap::default(),
            editor: nelix_view::editor::Config::default(),
        }
    }
}

impl Config {
    /// Reads the config of the user, and the one of the workspace if it is trusted. What is wrong in
    /// them is left out and returned.
    pub fn load() -> (Config, Vec<Mistake>) {
        let mut mistakes = Vec::new();
        let file = nelix_loader::config_file();
        let user = read(&file, &mut mistakes);

        let user_config = Config::default().with(user.clone(), &file, &mut mistakes);
        // We need to build a transient `WorkspaceTrust` just to ask whether the workspace is
        // trusted enough to load its `.nelix/config.toml`. The persisted-trust file on disk is the
        // source of truth either way; this transient instance has an empty cache and is dropped
        // after the check.
        let trust = WorkspaceTrust::new((&user_config.editor.workspace_trust).into());
        if !trust.query_current(TrustQuery::LocalConfig).is_trusted() {
            return (user_config, mistakes);
        }
        let file = nelix_loader::workspace_config_file();
        let workspace = read(&file, &mut mistakes);
        (
            user_config.with_workspace(user, workspace, &file, &mut mistakes),
            mistakes,
        )
    }

    /// Adds the config of a workspace to the one of the user, which was made from `user`.
    fn with_workspace(
        self,
        user: Table,
        mut workspace: Table,
        file: &Path,
        mistakes: &mut Vec<Mistake>,
    ) -> Config {
        // The editor settings are read together, since the ones of the workspace can change a part
        // of a table that the user wrote.
        if let (Some(user), Some(editor)) = (user.get("editor"), workspace.get_mut("editor")) {
            *editor = merge_toml_values(user.clone(), editor.clone(), 3);
        }
        let workspace_trust = self.editor.workspace_trust.clone();
        let mut config = self.with(workspace, file, mistakes);
        // editor.workspace-trust is global/user-scope only. Without this override, a
        // workspace's `.nelix/config.toml` could set `level = "insecure"`; once the user trusted
        // *that* workspace, refresh_config would re-load with the override merged in and from
        // then on every subsequent workspace in the session would be implicitly trusted. Pin
        // the gate's own configuration to the global file.
        config.editor.workspace_trust = workspace_trust;
        config
    }

    fn with(mut self, table: Table, file: &Path, mistakes: &mut Vec<Mistake>) -> Config {
        let has_editor = table.contains_key("editor");
        match parse(table) {
            Ok((raw, editor)) => {
                self.theme = raw.theme.or(self.theme);
                merge_keys(&mut self.keys, raw.keys.unwrap_or_default());
                if has_editor {
                    self.editor = editor;
                }
            }
            // The values were checked one by one, so this is only about how they go together.
            Err(message) => mistakes.push(Mistake {
                file: file.to_owned(),
                line: None,
                steps: Vec::new(),
                message,
            }),
        }
        self
    }
}

/// Finds the mistakes in the text of a `config.toml`.
pub fn mistakes_in(text: &str) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    read_text(Path::new("config.toml"), text, &mut mistakes);
    mistakes
}

/// Reads what is valid in a config file. A missing file is an empty one.
fn read(file: &Path, mistakes: &mut Vec<Mistake>) -> Table {
    match std::fs::read_to_string(file) {
        Ok(text) => read_text(file, &text, mistakes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Table::new(),
        Err(err) => {
            mistakes.push(Mistake::unreadable(file.to_owned(), &err));
            Table::new()
        }
    }
}

fn read_text(file: &Path, text: &str, mistakes: &mut Vec<Mistake>) -> Table {
    let mut file = Lenient::parse(file, text);
    let table = file.keep_valid(|table| parse(table.clone()).map(drop));
    mistakes.append(&mut file.mistakes);
    table
}

fn parse(table: Table) -> Result<(ConfigRaw, nelix_view::editor::Config), String> {
    let mut raw: ConfigRaw = table.try_into().map_err(message)?;
    let editor = raw.editor.take().map(toml::Value::try_into).transpose();
    Ok((raw, editor.map_err(message)?.unwrap_or_default()))
}

fn message(err: toml::de::Error) -> String {
    err.message().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the config of a user and maybe of a workspace, and the mistakes in them.
    fn load(user: &str, workspace: Option<&str>) -> (Config, Vec<String>) {
        let file = Path::new("config.toml");
        let mut mistakes = Vec::new();
        let user = read_text(file, user, &mut mistakes);
        let mut config = Config::default().with(user.clone(), file, &mut mistakes);
        if let Some(workspace) = workspace {
            let workspace = read_text(file, workspace, &mut mistakes);
            config = config.with_workspace(user, workspace, file, &mut mistakes);
        }
        let mistakes = mistakes.iter().map(ToString::to_string).collect();
        (config, mistakes)
    }

    impl Config {
        fn load_test(config: &str) -> Config {
            let (config, mistakes) = load(config, None);
            assert_eq!(mistakes, [""; 0]);
            config
        }
    }

    #[test]
    fn parsing_keymaps_config_file() {
        use crate::keymap;
        use nelix_core::hashmap;
        use nelix_view::document::Mode;

        let sample_keymaps = r#"
            [keys.insert]
            y = "move_line_down"
            S-C-a = "delete_selection"

            [keys.normal]
            A-F12 = "move_next_word_end"
        "#;

        let mut keys = keymap::default();
        merge_keys(
            &mut keys,
            hashmap! {
                Mode::Insert => keymap!({ "Insert mode"
                    "y" => move_line_down,
                    "S-C-a" => delete_selection,
                }),
                Mode::Normal => keymap!({ "Normal mode"
                    "A-F12" => move_next_word_end,
                }),
            },
        );

        assert_eq!(
            Config::load_test(sample_keymaps),
            Config {
                keys,
                ..Default::default()
            }
        );
    }

    #[test]
    fn keys_resolve_to_correct_defaults() {
        // From serde default
        let default_keys = Config::load_test("").keys;
        assert_eq!(default_keys, keymap::default());

        // From the Default trait
        let default_keys = Config::default().keys;
        assert_eq!(default_keys, keymap::default());
    }

    #[test]
    fn scalar_mode_keymap_is_config_error() {
        let (config, mistakes) = load("[keys]\nnormal = \"no_op\"\n", None);
        assert_eq!(config, Config::default());
        assert_eq!(
            mistakes,
            ["config.toml:2: `keys.normal`: `keys.normal` must be a table of key bindings"]
        );
    }

    #[test]
    fn workspace_config_is_added_to_the_user_config() {
        use crate::keymap;
        use nelix_core::hashmap;
        use nelix_view::document::Mode;

        let (config, mistakes) = load(
            "theme = \"nord\"\n[editor]\nscrolloff = 1\n[editor.lsp]\nenable = false\n\
             [keys.normal]\nq = \"no_op\"\n",
            Some(
                "[editor]\nscrolloff = 2\n[editor.lsp]\nsnippets = false\n\
                 [keys.normal]\nQ = \"no_op\"\n",
            ),
        );
        assert_eq!(mistakes, [""; 0]);
        assert!(config.theme.is_some());
        assert_eq!(config.editor.scrolloff, 2);
        assert!(!config.editor.lsp.enable && !config.editor.lsp.snippets);
        let mut keys = keymap::default();
        merge_keys(
            &mut keys,
            hashmap! {
                Mode::Normal => keymap!({ "Normal mode"
                    "q" | "Q" => no_op,
                }),
            },
        );
        assert_eq!(config.keys, keys);
    }

    #[test]
    fn a_mistake_leaves_the_other_settings() {
        for (text, mistake) in [
            (
                "[editor]\nscrolloff = 1\nnope = 1",
                "config.toml:3: `editor.nope`: ",
            ),
            (
                "[editor]\nscrolloff = 1\nmouse = 1",
                "config.toml:3: `editor.mouse`: ",
            ),
            ("[editor]\nscrolloff = 1\nmouse = ", "config.toml:3: "),
            (
                "editor.scrolloff = 1\n[keys.normal]\nq = 'nope'",
                "config.toml:3: `keys.normal.q`: ",
            ),
            (
                "editor.scrolloff = 1\ntheme = 1",
                "config.toml:2: `theme`: ",
            ),
        ] {
            for (user, workspace) in [(text, None), ("", Some(text))] {
                let (config, mistakes) = load(user, workspace);
                assert_eq!(config.editor.scrolloff, 1, "{text}");
                assert!(mistakes[0].starts_with(mistake), "{mistakes:?}");
                assert_eq!(mistakes.len(), 1);
            }
        }
    }

    #[test]
    fn a_workspace_does_not_change_how_far_it_is_trusted() {
        let workspace = "[editor.workspace-trust]\nlevel = 'insecure'";
        let (config, _) = load("", Some(workspace));
        assert_eq!(config, Config::default());
    }
}
