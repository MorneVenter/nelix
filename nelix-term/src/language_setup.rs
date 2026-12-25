//! Switches languages on and off: which server, linter and formatter they use, which tools that
//! needs, and what to write to `languages.toml`.

pub mod install;

use nelix_core::syntax::config::{Configuration, LanguageConfiguration};
use nelix_loader::config_file::{ConfigFile, Error, Step};
use nelix_tools::{FormatterOption, Language, List, Platform, ServerOption, Store};
use nelix_view::Editor;
use std::path::PathBuf;
use toml::Value;

use self::install::Work;
use crate::config::saving;

/// What a language uses. `None` stands for nothing, or for something that isn't one of the options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Choices {
    pub server: Option<&'static ServerOption>,
    pub linter: Option<&'static ServerOption>,
    pub formatter: Option<&'static FormatterOption>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// It has a server, which can be one that isn't among the options. A linter isn't enough.
    On { server: String },
    /// It can be set up.
    Off,
    /// It can't be set up, for this reason.
    Unavailable(String),
}

/// Says whether a command would start.
pub type IsThere<'a> = &'a dyn Fn(&str) -> bool;

pub fn is_there(command: &str) -> bool {
    nelix_loader::tools::which(command).is_ok()
}

fn config_of<'a>(config: &'a Configuration, id: &str) -> Option<&'a LanguageConfiguration> {
    config
        .language
        .iter()
        .find(|language| language.language_id == id)
}

/// The names of the servers of a language that would start.
fn servers<'a>(config: &'a Configuration, id: &str, is_there: IsThere) -> Vec<&'a str> {
    let language = config_of(config, id);
    let names = language.into_iter().flat_map(|l| &l.language_servers);
    names
        .map(|server| server.name.as_str())
        .filter(|name| {
            let server = config.language_server.get(*name);
            server.is_some_and(|server| is_there(&server.command))
        })
        .collect()
}

pub fn is_linter(language: &Language, server: &str) -> bool {
    language
        .linters
        .iter()
        .any(|option| option.server == server)
}

pub fn status(language: &'static Language, config: &Configuration, is_there: IsThere) -> Status {
    let id = language.ids.first().map_or("", String::as_str);
    let servers = servers(config, id, is_there);
    if let Some(server) = servers.iter().find(|server| !is_linter(language, server)) {
        return Status::On {
            server: (*server).to_owned(),
        };
    }
    let list = List::get();
    let result = language.servers.first().map_or(Ok(()), |server| {
        check_tools(list, server.tools(), &Platform::current())
    });
    match result {
        Ok(()) => Status::Off,
        Err(reason) => Status::Unavailable(reason),
    }
}

fn check_tools<'a>(
    list: &List,
    tools: impl Iterator<Item = &'a str>,
    platform: &Platform,
) -> Result<(), String> {
    for tool in tools.filter_map(|name| list.tool(name)) {
        list.check(tool, platform).map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// Whether a part of a language can be installed here, or the reason why not.
pub fn can_install(tools: &[&str]) -> Result<(), String> {
    check_tools(List::get(), tools.iter().copied(), &Platform::current())
}

impl Choices {
    /// What is used now.
    pub fn current(language: &'static Language, config: &Configuration, is_there: IsThere) -> Self {
        let id = language.ids.first().map_or("", String::as_str);
        let servers = servers(config, id, is_there);
        let find = |options: &'static [ServerOption]| {
            servers
                .iter()
                .find_map(|name| options.iter().find(|option| option.server == *name))
        };
        let command = config_of(config, id)
            .and_then(|language| language.formatter.as_ref())
            .map(|formatter| formatter.command.as_str())
            .filter(|command| is_there(command));
        let formatter = language
            .formatters
            .iter()
            .find(|option| option.command.as_deref() == command);
        Self {
            server: find(&language.servers),
            linter: find(&language.linters),
            formatter,
        }
    }

    /// What to use when a language is switched on: the best option of each kind that runs here.
    pub fn recommended(language: &'static Language) -> Self {
        let runs = |tools: &[&str]| can_install(tools).is_ok();
        let mut linters = language.linters.iter();
        let mut formatters = language.formatters.iter();
        Self {
            server: language.servers.first(),
            linter: linters.find(|option| runs(&option.tools().collect::<Vec<_>>())),
            formatter: formatters
                .find(|option| runs(&option.tool.as_deref().into_iter().collect::<Vec<_>>())),
        }
    }

    pub fn tools(&self) -> Vec<&'static str> {
        let servers = self.server.into_iter().chain(self.linter);
        let formatter = self.formatter.and_then(|option| option.tool.as_deref());
        let mut tools = Vec::new();
        for tool in servers.flat_map(ServerOption::tools).chain(formatter) {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
        tools
    }

    /// The tools that have to be installed, because the computer has no copy.
    pub fn missing_tools(&self, is_there: IsThere) -> Vec<&'static str> {
        let list = List::get();
        let mut tools = self.tools();
        tools.retain(|name| {
            let tool = list.tool(name);
            tool.is_some_and(|tool| !tool.commands.keys().any(|command| is_there(command)))
        });
        tools
    }

    /// Writes the choices to `languages.toml`, but only what the config doesn't say already.
    /// `is_there` must also know the commands that are being installed.
    pub fn write(
        &self,
        language: &Language,
        config: &Configuration,
        is_there: IsThere,
        file: &mut ConfigFile,
    ) -> Result<(), Error> {
        for id in &language.ids {
            let options: Vec<_> = self
                .server
                .into_iter()
                .chain(self.linter)
                .filter(|option| option.is_for(id))
                .collect();
            let wanted: Vec<_> = options
                .iter()
                .map(|option| option.server.as_str())
                .collect();
            if servers(config, id, is_there) != wanted {
                let servers = options
                    .iter()
                    .map(|option| self.server_value(language, option));
                file.set(
                    &step(id, "language-servers"),
                    &Value::Array(servers.collect()),
                )?;
            }

            let command = config_of(config, id)
                .and_then(|language| language.formatter.as_ref())
                .map(|formatter| formatter.command.as_str());
            match self.formatter {
                Some(FormatterOption {
                    command: Some(wanted),
                    args,
                    ..
                }) if command != Some(wanted) => {
                    let formatter = toml::Table::from_iter([
                        ("command".to_owned(), wanted.clone().into()),
                        ("args".to_owned(), args.clone().into()),
                    ]);
                    file.set(&step(id, "formatter"), &formatter.into())?;
                }
                Some(FormatterOption { command: None, .. }) => {
                    file.remove(&step(id, "formatter"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A linter may only format if there is no choice of formatters, as for Python, where the linter
    /// is the formatter.
    fn server_value(&self, language: &Language, option: &ServerOption) -> Value {
        let is_linter = self.linter == Some(option);
        if !is_linter || language.formatters.is_empty() {
            return option.server.clone().into();
        }
        toml::toml! {
            name = (option.server.clone())
            except-features = ["format"]
        }
        .into()
    }
}

pub fn formats_on_save(language: &Language, config: &Configuration) -> bool {
    let id = language.ids.first();
    id.and_then(|id| config_of(config, id))
        .is_some_and(|language| language.auto_format)
}

pub fn set_format_on_save(
    language: &Language,
    enable: bool,
    file: &mut ConfigFile,
) -> Result<(), Error> {
    for id in &language.ids {
        file.set(&step(id, "auto-format"), &enable.into())?;
    }
    Ok(())
}

/// Switches a language off. `is_there` must not know the commands that are removed. Servers that
/// aren't from Nelix stay installed, so the config has to say that they aren't wanted.
pub fn write_off(
    language: &Language,
    config: &Configuration,
    is_there: IsThere,
    file: &mut ConfigFile,
) -> Result<(), Error> {
    for id in &language.ids {
        file.remove(&step(id, "formatter"));
        if servers(config, id, is_there).is_empty() {
            file.remove(&step(id, "language-servers"));
        } else {
            file.set(&step(id, "language-servers"), &Value::Array(Vec::new()))?;
        }
    }
    Ok(())
}

/// The tools of a language that no other language uses.
pub fn tools_only_for(
    language: &Language,
    config: &Configuration,
    is_there: IsThere,
) -> Vec<&'static str> {
    let list = List::get();
    let used: Vec<_> = list
        .languages
        .iter()
        .filter(|other| other.name != language.name)
        .flat_map(|other| Choices::current(other, config, is_there).tools())
        .collect();
    let tools = list.tools.iter().map(|tool| tool.name.as_str());
    tools
        .filter(|tool| language.tools().any(|other| other == *tool) && !used.contains(tool))
        .collect()
}

/// The way to a setting of a language in `languages.toml`.
fn step(id: &str, key: &str) -> Vec<Step> {
    vec![
        Step::Key("language".to_owned()),
        Step::Named(id.to_owned()),
        Step::Key(key.to_owned()),
    ]
}

/// Installs what the choices need and writes them to a `languages.toml`. All of it happens in the
/// background, and nothing is written if the installation fails.
pub fn set_up(editor: &mut Editor, language: &'static Language, choices: Choices, file: PathBuf) {
    let tools = choices.missing_tools(&is_there);
    let work = Work::Install(tools.into_iter().map(str::to_owned).collect());
    install::start(editor, language.name.clone(), work, move |editor| {
        let (config, _) = nelix_core::config::user_lang_config(&editor.workspace_trust);
        saving::edit(editor, &file, |file| {
            choices.write(language, &config, &is_there, file)
        })?;
        Ok(())
    });
}

/// Removes the tools that only this language uses and switches it off in a `languages.toml`.
pub fn turn_off(editor: &mut Editor, language: &'static Language, file: PathBuf) {
    let (config, _) = nelix_core::config::user_lang_config(&editor.workspace_trust);
    let installed = Store::open().installed();
    let tools = tools_only_for(language, &config, &is_there);
    let tools = tools
        .into_iter()
        .filter(|tool| installed.contains_key(*tool));
    let work = Work::Remove(tools.map(str::to_owned).collect());
    install::start(editor, language.name.clone(), work, move |editor| {
        let (config, _) = nelix_core::config::user_lang_config(&editor.workspace_trust);
        saving::edit(editor, &file, |file| {
            write_off(language, &config, &is_there, file)
        })?;
        stop_unused_servers(editor, language);
        crate::handlers::language_setup::decline(language)
    });
}

/// Stops the servers that only the files of this language use.
fn stop_unused_servers(editor: &mut Editor, language: &Language) {
    let mut unused = Vec::new();
    let mut used = Vec::new();
    for document in editor.documents() {
        let is_of_language = document
            .language_id()
            .is_some_and(|id| language.ids.iter().any(|other| other == id));
        let names = document.language_servers().map(|ls| ls.name().to_owned());
        if is_of_language {
            unused.extend(names);
        } else {
            used.extend(names);
        }
    }
    unused.retain(|name| !used.contains(name));
    for name in unused {
        editor.stop_language_server(&name);
        editor.language_servers.allow_start(&name);
    }
}

/// Tools and the size of their downloads, such as `ty and ruff (24 MB)`.
pub fn describe_download(tools: &[&str]) -> String {
    let list = List::get();
    let platform = Platform::current();
    let store = Store::open();
    let mut parts: Vec<_> = tools.iter().filter_map(|name| list.tool(name)).collect();
    for index in 0..parts.len() {
        if let Some(runtime) = list.runtime_of(parts[index])
            && !store.has_package(&runtime.name, &runtime.version)
            && !parts.iter().any(|part| part.name == runtime.name)
        {
            parts.push(runtime);
        }
    }
    let sizes = parts
        .iter()
        .filter_map(|tool| tool.download_size(&platform));
    let size: u64 = sizes.sum();
    let names = match tools {
        [] => return String::new(),
        [name] => (*name).to_owned(),
        [names @ .., last] => format!("{} and {last}", names.join(", ")),
    };
    if size == 0 {
        return names;
    }
    format!("{names} ({})", install::format_size(size))
}

#[cfg(test)]
mod test {
    use super::*;

    fn language(name: &str) -> &'static Language {
        let languages = &List::get().languages;
        languages.iter().find(|l| l.name == name).unwrap()
    }

    fn config(text: &str) -> Configuration {
        let defaults = nelix_loader::config::default_lang_config();
        let config = toml::from_str(text).unwrap();
        nelix_loader::merge_toml_values(defaults, config, 3)
            .try_into()
            .unwrap()
    }

    /// Writes the choices to an empty file and returns its contents.
    fn written(choices: &Choices, name: &str, before: &str, there: &[&str]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("languages.toml");
        std::fs::write(&path, before).unwrap();
        let mut file = ConfigFile::read(path).unwrap();
        let is_there = |command: &str| there.contains(&command);
        choices
            .write(language(name), &config(before), &is_there, &mut file)
            .unwrap();
        file.contents()
    }

    #[test]
    fn every_option_is_in_the_default_languages() {
        let config = config("");
        for language in &List::get().languages {
            for id in &language.ids {
                assert!(config_of(&config, id).is_some(), "{id}");
            }
            for option in language.servers.iter().chain(&language.linters) {
                let server = &config.language_server[&option.server];
                let tools = option.tools().filter_map(|name| List::get().tool(name));
                let provided = tools.flat_map(|tool| tool.commands.keys());
                assert!(
                    provided.into_iter().any(|name| *name == server.command),
                    "{}",
                    option.server
                );
            }
        }
    }

    #[test]
    fn a_language_is_on_if_a_server_starts() {
        let python = language("Python");
        let config = config("");
        let status = |there: &[&str]| status(python, &config, &|command| there.contains(&command));
        let on = |server: &str| Status::On {
            server: server.to_owned(),
        };
        assert_eq!(status(&[]), Status::Off);
        assert_eq!(status(&["pylsp"]), on("pylsp"));
        assert_eq!(status(&["ty", "pylsp"]), on("ty"));
        assert_eq!(status(&["ruff"]), Status::Off);
    }

    #[test]
    fn defaults_are_not_written() {
        let rust = Choices::recommended(language("Rust"));
        assert_eq!(written(&rust, "Rust", "", &["rust-analyzer"]), "");
        let python = Choices::recommended(language("Python"));
        assert_eq!(written(&python, "Python", "", &["ty", "ruff"]), "");
    }

    #[test]
    fn other_choices_are_written_for_every_part_of_the_language() {
        let typescript = language("TypeScript");
        let choices = Choices {
            server: typescript.servers.first(),
            linter: typescript.linters.first(),
            formatter: typescript.formatters.first(),
        };
        let there = ["typescript-language-server", "biome", "prettier"];
        let text = written(&choices, "TypeScript", "", &there);
        let config = config(&text);
        for id in &typescript.ids {
            let language = config_of(&config, id).unwrap();
            let [server, linter] = language.language_servers.as_slice() else {
                panic!("{text}");
            };
            assert_eq!(server.name, "typescript-language-server");
            assert_eq!(linter.name, "biome-lsp-proxy");
            use nelix_core::syntax::config::LanguageServerFeature::{Diagnostics, Format};
            assert!(linter.has_feature(Diagnostics) && !linter.has_feature(Format));
            assert_eq!(language.formatter.as_ref().unwrap().command, "prettier");
        }
        let is_there = |command: &str| there.contains(&command);
        assert_eq!(Choices::current(typescript, &config, &is_there), choices);
        // Writing them again changes nothing.
        assert_eq!(written(&choices, "TypeScript", &text, &there), text);

        let builtin = Choices {
            formatter: typescript.formatters.iter().find(|f| f.command.is_none()),
            linter: None,
            ..choices
        };
        let text = written(&builtin, "TypeScript", &text, &there);
        assert!(
            !text.contains("prettier") && !text.contains("biome"),
            "{text}"
        );
    }

    #[test]
    fn the_only_formatter_keeps_formatting() {
        let python = language("Python");
        let choices = Choices {
            server: python.servers.last(),
            linter: python.linters.first(),
            formatter: None,
        };
        let text = written(&choices, "Python", "", &["basedpyright-langserver", "ruff"]);
        let config = config(&text);
        let servers = &config_of(&config, "python").unwrap().language_servers;
        assert_eq!(servers[0].name, "basedpyright");
        use nelix_core::syntax::config::LanguageServerFeature::Format;
        assert!(servers[1].name == "ruff" && servers[1].has_feature(Format));
    }

    #[test]
    fn a_linter_is_only_used_where_it_belongs() {
        let go = language("Go");
        let choices = Choices {
            server: go.servers.first(),
            linter: go.linters.first(),
            formatter: None,
        };
        let there = ["gopls", "golangci-lint-langserver"];
        assert_eq!(written(&choices, "Go", "", &there), "");
        assert_eq!(
            choices.tools(),
            ["gopls", "golangci-lint-langserver", "golangci-lint"]
        );
    }

    #[test]
    fn a_language_that_is_off_starts_nothing() {
        let check = |there: &[&str], expected: &str| {
            let dir = tempfile::tempdir().unwrap();
            let mut file = ConfigFile::read(dir.path().join("languages.toml")).unwrap();
            let is_there = |command: &str| there.contains(&command);
            write_off(language("Rust"), &config(""), &is_there, &mut file).unwrap();
            assert_eq!(file.contents(), expected);
        };
        check(&[], "");
        check(
            &["rust-analyzer"],
            "[[language]]\nname = \"rust\"\nlanguage-servers = []\n",
        );
    }

    #[test]
    fn tools_that_another_language_uses_stay() {
        let config = config("");
        let there = |command: &str| {
            [
                "vscode-html-language-server",
                "vscode-css-language-server",
                "clangd",
            ]
            .contains(&command)
        };
        let tools = |name| tools_only_for(language(name), &config, &there);
        assert!(!tools("HTML").contains(&"vscode-langservers"));
        assert!(!tools("C").contains(&"clangd"));
        assert!(tools("Rust").contains(&"rust-analyzer"));
    }
}
