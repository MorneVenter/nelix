//! The tools and languages in `tools.toml`.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::{Error, Platform, Result};

static LIST: LazyLock<List> = LazyLock::new(|| {
    let mut list: List =
        toml::from_str(include_str!("../tools.toml")).expect("tools.toml should be valid");
    list.share_options();
    list
});

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct List {
    #[serde(rename = "program")]
    pub programs: Vec<Program>,
    #[serde(rename = "tool")]
    pub tools: Vec<Tool>,
    #[serde(rename = "language")]
    pub languages: Vec<Language>,
}

/// Something that has to be installed already, such as Go.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Program {
    pub command: String,
    pub name: String,
    pub homepage: String,
    pub min_version: Option<u32>,
    #[serde(default)]
    pub version_args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Tool {
    pub name: String,
    pub about: String,
    pub version: String,
    pub license: String,
    pub homepage: String,
    /// What it needs that Nelix doesn't install.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Whether it is only there for other tools to run on.
    #[serde(default)]
    pub runtime: bool,
    pub commands: BTreeMap<String, Command>,
    #[serde(default)]
    pub downloads: BTreeMap<String, Download>,
    /// Whether it is a package of npm, which is listed in `locks`.
    #[serde(default)]
    pub npm: bool,
    /// The bytes to download for a package of npm.
    pub size: Option<u64>,
    /// The package to build with Go, which is listed in `locks`.
    pub go: Option<String>,
}

/// How a program in a package is started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Command {
    /// The file in the package. `.exe` is added on Windows if the file runs by itself.
    pub run: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_windows: Option<String>,
    /// `node`, `python`, or one of the programs in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// Arguments for the program that runs the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Download {
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub glibc: bool,
}

/// A language that Nelix can set up, with the best option of each kind first.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Language {
    pub name: String,
    /// The languages in `languages.toml` that belong to it.
    pub ids: Vec<String>,
    /// Another language that has the same options.
    same_as: Option<String>,
    #[serde(default)]
    pub servers: Vec<ServerOption>,
    #[serde(default)]
    pub linters: Vec<ServerOption>,
    #[serde(default)]
    pub formatters: Vec<FormatterOption>,
}

/// A language server or a linter, which has to be a language server too.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ServerOption {
    /// The name in the `language-server` table of `languages.toml`.
    pub server: String,
    pub tool: String,
    /// Tools that it runs itself.
    #[serde(default)]
    pub also: Vec<String>,
    name: Option<String>,
    #[serde(default)]
    pub help: String,
    /// The languages it is for, if it isn't for all of them.
    ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct FormatterOption {
    pub name: String,
    /// Without a tool and a command, the language server formats.
    pub tool: Option<String>,
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
}

impl List {
    /// The list that this version of Nelix comes with.
    pub fn get() -> &'static Self {
        &LIST
    }

    fn share_options(&mut self) {
        for index in 0..self.languages.len() {
            let Some(other) = self.languages[index].same_as.clone() else {
                continue;
            };
            let other = self
                .languages
                .iter()
                .find(|language| language.name == other);
            let options = other.map(|language| {
                (
                    language.servers.clone(),
                    language.linters.clone(),
                    language.formatters.clone(),
                )
            });
            if let Some(options) = options {
                let language = &mut self.languages[index];
                (language.servers, language.linters, language.formatters) = options;
            }
        }
    }

    pub fn tool(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().find(|tool| tool.name == name)
    }

    pub fn program(&self, command: &str) -> Option<&Program> {
        self.programs
            .iter()
            .find(|program| program.command == command)
    }

    /// The language that a language in `languages.toml` belongs to.
    pub fn language(&self, id: &str) -> Option<&Language> {
        self.languages
            .iter()
            .find(|language| language.ids.iter().any(|other| other == id))
    }

    /// The tool that another tool runs on.
    pub fn runtime_of(&self, tool: &Tool) -> Option<&Tool> {
        let with = tool.commands.values().find_map(|c| c.with.as_deref())?;
        self.tool(with).filter(|tool| tool.runtime)
    }

    /// Whether a tool can be installed, without starting any program.
    pub fn check(&self, tool: &Tool, platform: &Platform) -> Result<()> {
        if let Some(runtime) = self.runtime_of(tool) {
            self.check(runtime, platform)?;
        }
        if !tool.downloads.is_empty() {
            let download = tool.download(platform).ok_or_else(|| Error::NoBuild {
                tool: tool.name.clone(),
            })?;
            if download.glibc && !platform.runs_glibc {
                return Err(Error::NeedsGlibc {
                    tool: tool.name.clone(),
                });
            }
        }
        for command in &tool.requires {
            if nelix_stdx::env::which(command).is_err() {
                return Err(self.missing(tool, command));
            }
        }
        Ok(())
    }

    fn missing(&self, tool: &Tool, command: &str) -> Error {
        let program = self.program(command);
        let name = |program: &Program| match program.min_version {
            Some(version) => format!("{} {version} or newer", program.name),
            None => program.name.clone(),
        };
        Error::MissingProgram {
            tool: tool.name.clone(),
            program: program.map_or_else(|| command.to_owned(), name),
            homepage: program.map_or_else(String::new, |program| program.homepage.clone()),
        }
    }

    /// Whether the required programs are new enough. This starts them.
    pub fn check_versions(&self, tool: &Tool) -> Result<()> {
        for command in &tool.requires {
            let Some(program) = self.program(command) else {
                continue;
            };
            let Some(min_version) = program.min_version else {
                continue;
            };
            let version = nelix_stdx::env::which(command).ok().and_then(|path| {
                let output = std::process::Command::new(path)
                    .args(&program.version_args)
                    .output()
                    .ok()?;
                // Java writes its version to the error output.
                [output.stdout, output.stderr]
                    .iter()
                    .find_map(|output| major_version(&String::from_utf8_lossy(output)))
            });
            if version.is_none_or(|version| version < min_version) {
                return Err(self.missing(tool, command));
            }
        }
        Ok(())
    }
}

/// The first number in the first thing that looks like a version, such as `21.0.2` or `"21"`.
fn major_version(output: &str) -> Option<u32> {
    let lines = output
        .lines()
        .filter(|line| !line.contains("JAVA_TOOL_OPTIONS"));
    let mut words = lines.flat_map(str::split_whitespace);
    words.find_map(|word| {
        let word = word.trim_matches('"');
        word.starts_with(|c: char| c.is_ascii_digit())
            .then(|| word.split(|c: char| !c.is_ascii_digit()).next())
            .flatten()?
            .parse()
            .ok()
    })
}

impl Tool {
    pub fn download(&self, platform: &Platform) -> Option<&Download> {
        let names = platform.names();
        names.iter().find_map(|name| self.downloads.get(name))
    }

    /// The address for a download, with the version filled in.
    pub fn url(&self, download: &Download) -> String {
        download.url.replace("{version}", &self.version)
    }

    /// The bytes to download, if that is known.
    pub fn download_size(&self, platform: &Platform) -> Option<u64> {
        self.size
            .or_else(|| self.download(platform).map(|download| download.size))
    }
}

impl Command {
    pub fn file(&self, windows: bool) -> String {
        match (&self.run_windows, &self.with) {
            (Some(run), _) if windows => run.clone(),
            (None, None) if windows => format!("{}.exe", self.run),
            _ => self.run.clone(),
        }
    }
}

impl Language {
    /// Every tool that one of the options uses.
    pub fn tools(&self) -> impl Iterator<Item = &str> {
        let servers = self.servers.iter().chain(&self.linters);
        servers
            .flat_map(ServerOption::tools)
            .chain(self.formatters.iter().filter_map(|f| f.tool.as_deref()))
    }
}

impl ServerOption {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.server)
    }

    pub fn tools(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.tool)
            .chain(&self.also)
            .map(String::as_str)
    }

    pub fn is_for(&self, id: &str) -> bool {
        self.ids
            .as_ref()
            .is_none_or(|ids| ids.iter().any(|other| other == id))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::collections::HashSet;

    const PLATFORMS: [&str; 7] = [
        "linux-x86_64",
        "linux-aarch64",
        "macos-x86_64",
        "macos-aarch64",
        "windows-x86_64",
        "windows-aarch64",
        "any",
    ];

    #[test]
    fn every_download_can_be_verified() {
        for tool in &List::get().tools {
            let name = &tool.name;
            assert!(!tool.commands.is_empty(), "{name}");
            let sources = [!tool.downloads.is_empty(), tool.npm, tool.go.is_some()];
            assert_eq!(sources.iter().filter(|is| **is).count(), 1, "{name}");
            for (platform, download) in &tool.downloads {
                assert!(PLATFORMS.contains(&platform.as_str()), "{name} {platform}");
                assert!(download.url.starts_with("https://"), "{name} {platform}");
                assert!(download.url.contains("{version}"), "{name} {platform}");
                assert_eq!(download.sha256.len(), 64, "{name} {platform}");
                assert!(download.size > 0, "{name} {platform}");
            }
            if tool.npm {
                let lock = crate::npm::Lock::of(tool).unwrap();
                assert!(lock.packages().count() > 0, "{name}");
                assert!(tool.size.is_some(), "{name}");
            }
            if tool.go.is_some() {
                crate::go::lock(tool).unwrap();
            }
        }
    }

    #[test]
    fn everything_that_is_named_is_in_the_list() {
        let list = List::get();
        for tool in &list.tools {
            for program in &tool.requires {
                assert!(list.program(program).is_some(), "{program}");
            }
            for command in tool.commands.values() {
                if let Some(with) = &command.with {
                    let is_known = list.tool(with).is_some_and(|tool| tool.runtime)
                        || tool.requires.contains(with);
                    assert!(is_known, "{with}");
                }
            }
        }
        let mut used = HashSet::new();
        for language in &list.languages {
            assert!(!language.servers.is_empty(), "{}", language.name);
            for name in language.tools() {
                let tool = list.tool(name).unwrap_or_else(|| panic!("{name}"));
                used.insert(name);
                used.extend(list.runtime_of(tool).map(|tool| tool.name.as_str()));
            }
            for formatter in &language.formatters {
                assert_eq!(formatter.tool.is_some(), formatter.command.is_some());
            }
        }
        for tool in &list.tools {
            assert!(used.contains(tool.name.as_str()), "{} is unused", tool.name);
        }
    }

    fn platform(os: &'static str, arch: &'static str) -> Platform {
        Platform {
            os,
            arch,
            runs_glibc: false,
        }
    }

    #[test]
    fn a_tool_says_where_it_does_not_run() {
        let list = List::get();
        let clangd = list.tool("clangd").unwrap();
        let check = |platform| list.check(clangd, &platform);
        assert!(check(platform("macos", "aarch64")).is_ok());
        assert!(check(platform("windows", "aarch64")).is_ok());
        let result = check(platform("linux", "aarch64"));
        assert!(matches!(result, Err(Error::NoBuild { .. })));
        let result = check(platform("linux", "x86_64"));
        assert!(matches!(result, Err(Error::NeedsGlibc { .. })));
        let ruff = list.tool("ruff").unwrap();
        assert!(list.check(ruff, &platform("linux", "x86_64")).is_ok());
        // Prettier runs on Node.js, which needs glibc.
        let prettier = list.tool("prettier").unwrap();
        let result = list.check(prettier, &platform("linux", "x86_64"));
        assert!(matches!(result, Err(Error::NeedsGlibc { tool }) if tool == "node"));
    }

    #[test]
    fn versions_are_read_from_what_programs_print() {
        let java = "Picked up JAVA_TOOL_OPTIONS: -Da=1\nopenjdk version \"21.0.2\" 2024-01-16\n";
        assert_eq!(major_version(java), Some(21));
        assert_eq!(major_version("11.0.100\n"), Some(11));
        assert_eq!(major_version("openjdk version \"25\" 2025-09-16"), Some(25));
        assert_eq!(major_version("not found"), None);
    }
}
