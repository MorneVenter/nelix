//! The config files that the menu reads and changes.

use std::path::PathBuf;

use nelix_core::syntax::config::Configuration;
use nelix_loader::{
    config_file::{ConfigFile, Error, Step, keys},
    workspace_trust::TrustQuery,
};
use nelix_view::{
    Editor,
    editor::{
        Config as EditorConfig,
        settings::{SETTINGS, Setting},
    },
    theme,
};
use serde_json::Value;

use super::value::to_toml;
use crate::config::Config;

/// Where changes are saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    User,
    Workspace,
}

impl Scope {
    pub fn config_file(self) -> PathBuf {
        match self {
            Self::User => nelix_loader::config_file(),
            Self::Workspace => nelix_loader::workspace_config_file(),
        }
    }

    pub fn languages_file(self) -> PathBuf {
        match self {
            Self::User => nelix_loader::lang_config_file(),
            Self::Workspace => nelix_loader::workspace_lang_config_file(),
        }
    }
}

/// Whether the config of the workspace is used at all.
pub fn is_workspace_trusted(editor: &Editor) -> bool {
    let trust = &editor.workspace_trust;
    trust.query_current(TrustQuery::LocalConfig).is_trusted()
}

/// What the files said when they were last read.
pub struct Files {
    pub config: Config,
    pub languages: Configuration,
    user: Option<ConfigFile>,
    workspace: Option<ConfigFile>,
}

impl Files {
    pub fn read(editor: &Editor) -> Self {
        let read = |scope: Scope| ConfigFile::read(scope.config_file()).ok();
        let is_trusted = is_workspace_trusted(editor);
        Self {
            // The mistakes were shown when the config was loaded.
            config: Config::load().0,
            languages: nelix_core::config::user_lang_config(&editor.workspace_trust).0,
            user: read(Scope::User),
            workspace: is_trusted.then(|| read(Scope::Workspace)).flatten(),
        }
    }

    pub fn get(&self, scope: Scope) -> Option<&ConfigFile> {
        match scope {
            Scope::User => self.user.as_ref(),
            Scope::Workspace => self.workspace.as_ref(),
        }
    }

    pub fn is_set(&self, scope: Scope, steps: &[Step]) -> bool {
        self.get(scope)
            .is_some_and(|file| file.get(steps).is_some())
    }
}

pub fn setting_steps(setting: &Setting) -> Vec<Step> {
    keys(&format!("editor.{}", setting.name))
}

/// Writes a setting, or removes it if there is no value.
pub fn set_setting(
    file: &mut ConfigFile,
    setting: &Setting,
    value: Option<&Value>,
) -> Result<(), Error> {
    write_out_section(file, setting)?;
    let steps = setting_steps(setting);
    match value.and_then(to_toml) {
        Some(value) => file.set(&steps, &value),
        None => {
            file.remove(&steps);
            Ok(())
        }
    }
}

/// Some sections can be written as a single value, such as `gutters = ["diff"]`. That leaves no
/// place for other settings, so it is replaced by the settings that it stands for.
fn write_out_section(file: &mut ConfigFile, setting: &Setting) -> Result<(), Error> {
    let Some(section) = setting.section() else {
        return Ok(());
    };
    let steps = keys(&format!("editor.{section}"));
    let Some(value) = file.get(&steps).filter(|value| !value.is_table()) else {
        return Ok(());
    };
    let editor = toml::Table::from_iter([(section.to_owned(), value)]);
    let Ok(config) = toml::Value::Table(editor).try_into::<EditorConfig>() else {
        return Ok(());
    };
    file.remove(&steps);
    let defaults = EditorConfig::default();
    for setting in SETTINGS.iter().filter(|s| s.section() == Some(section)) {
        let value = config.setting(setting.name);
        if value != defaults.setting(setting.name)
            && let Some(value) = value.as_ref().and_then(to_toml)
        {
            file.set(&setting_steps(setting), &value)?;
        }
    }
    Ok(())
}

/// The theme for one of the modes of the terminal, or for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePart {
    Both,
    Light,
    Dark,
}

impl ThemePart {
    pub const ALL: [Self; 3] = [Self::Both, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Theme",
            Self::Light => "Theme in light mode",
            Self::Dark => "Theme in dark mode",
        }
    }

    /// The name of its theme, or `None` if it has none of its own.
    pub fn name(self, theme: Option<&theme::Config>) -> Option<&str> {
        match (self, theme) {
            (Self::Both, None) => Some("default"),
            (Self::Both, Some(theme::Config::Constant(name))) => Some(name),
            (Self::Light, Some(theme::Config::Adaptive { light, .. })) => Some(light),
            (Self::Dark, Some(theme::Config::Adaptive { dark, .. })) => Some(dark),
            _ => None,
        }
    }

    /// Chooses a theme. The other mode keeps the one that it had.
    pub fn set(
        self,
        file: &mut ConfigFile,
        current: Option<&theme::Config>,
        name: &str,
    ) -> Result<(), Error> {
        let key = match self {
            Self::Both => return file.set(&keys("theme"), &name.into()),
            Self::Light => "light",
            Self::Dark => "dark",
        };
        if file
            .get(&keys("theme"))
            .is_some_and(|theme| theme.is_table())
        {
            return file.set(&keys(&format!("theme.{key}")), &name.into());
        }
        let mode = |part: Self, mode| match current {
            _ if part == self => name.to_owned(),
            Some(theme) => theme.choose(Some(mode)).to_owned(),
            None => "default".to_owned(),
        };
        let table = toml::Table::from_iter([
            (
                "light".to_owned(),
                mode(Self::Light, theme::Mode::Light).into(),
            ),
            (
                "dark".to_owned(),
                mode(Self::Dark, theme::Mode::Dark).into(),
            ),
        ]);
        file.set(&keys("theme"), &table.into())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Changes a file with these contents and returns the new ones.
    fn change(text: &str, change: impl FnOnce(&mut ConfigFile) -> Result<(), Error>) -> String {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, text).unwrap();
        let mut file = ConfigFile::read(path).unwrap();
        change(&mut file).unwrap();
        file.contents()
    }

    #[test]
    fn every_setting_can_be_saved_and_read_again() {
        let defaults = EditorConfig::default();
        for setting in SETTINGS {
            let value = defaults.setting(setting.name).unwrap();
            let text = change("", |file| set_setting(file, setting, Some(&value)));
            let mut table: toml::Table = toml::from_str(&text).unwrap();
            let config: EditorConfig = match table.remove("editor") {
                Some(editor) => editor.try_into().unwrap(),
                None => continue,
            };
            assert_eq!(
                config.setting(setting.name),
                Some(value),
                "{}",
                setting.name
            );
        }
    }

    #[test]
    fn a_section_that_is_one_value_is_written_out() {
        let setting = Setting::find("gutters.line-numbers.min-width").unwrap();
        let text = change("[editor]\ngutters = [\"diff\"]\n", |file| {
            set_setting(file, setting, Some(&5.into()))
        });
        let config: toml::Table = toml::from_str(&text).unwrap();
        let config: EditorConfig = config["editor"].clone().try_into().unwrap();
        let value = |name| config.setting(name).unwrap();
        assert_eq!(value("gutters.layout"), serde_json::json!(["diff"]));
        assert_eq!(value("gutters.line-numbers.min-width"), 5);
    }

    #[test]
    fn a_reset_leaves_nothing_behind() {
        let setting = Setting::find("search.smart-case").unwrap();
        let text = change(
            "theme = \"nord\"\n\n[editor.search]\nsmart-case = false\n",
            |file| set_setting(file, setting, None),
        );
        assert_eq!(text, "theme = \"nord\"\n");
    }

    #[test]
    fn light_and_dark_mode_get_their_own_theme() {
        let set = |text: &str, part: ThemePart| {
            let table: toml::Table = toml::from_str(text).unwrap();
            let theme = table.get("theme").cloned();
            let theme: Option<theme::Config> = theme.map(|theme| theme.try_into().unwrap());
            change(text, |file| part.set(file, theme.as_ref(), "new"))
        };
        assert_eq!(set("", ThemePart::Both), "theme = \"new\"\n");
        assert_eq!(
            set("theme = \"old\"\n", ThemePart::Light),
            "theme = { dark = \"old\", light = \"new\" }\n"
        );
        assert_eq!(
            set(
                "[theme]\nlight = \"a\" # mine\ndark = \"b\"\n",
                ThemePart::Dark
            ),
            "[theme]\nlight = \"a\" # mine\ndark = \"new\"\n"
        );
        assert_eq!(
            set("theme = { light = \"a\", dark = \"b\" }\n", ThemePart::Both),
            "theme = \"new\"\n"
        );
    }
}
