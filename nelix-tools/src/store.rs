//! The folder with the installed tools.
//!
//! - `packages/<tool>/<version>` has the files of a tool, and `package.toml` says how to start it.
//! - `bin` has a script for each command.
//! - `installed.toml` says which version of each tool is used, and which one was used before.
//! - `tmp` has downloads until they are complete.

use std::{
    collections::BTreeMap,
    fs::File,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use nelix_loader::tools::script_name;
use serde::{Deserialize, Serialize};

use crate::list::Command;

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

/// The versions of a tool that are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    /// The version to go back to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
}

/// How an installed package is started. The list may say something else about newer versions.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    /// The tool that it runs on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<Runtime>,
    /// The bytes that its files take.
    #[serde(default)]
    pub size: u64,
    pub commands: BTreeMap<String, Command>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Runtime {
    pub tool: String,
    pub version: String,
    /// The program in the package of the runtime.
    pub run: String,
}

const PACKAGE_FILE: &str = "package.toml";

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The folder where Nelix looks for tools.
    pub fn open() -> Self {
        Self::new(nelix_loader::tools::dir())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Keeps another Nelix from changing the tools until the result is dropped.
    pub fn lock(&self) -> Result<File> {
        std::fs::create_dir_all(&self.dir)
            .with_context(|| format!("couldn't create {}", self.dir.display()))?;
        let file = File::create(self.dir.join("lock")).context("couldn't create a lock file")?;
        file.lock().context("couldn't lock the tools")?;
        Ok(file)
    }

    pub fn package_dir(&self, tool: &str, version: &str) -> PathBuf {
        self.dir.join("packages").join(tool).join(version)
    }

    pub fn temp_dir(&self) -> Result<tempfile::TempDir> {
        let dir = self.dir.join("tmp");
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("couldn't create {}", dir.display()))?;
        tempfile::tempdir_in(&dir).context("couldn't create a folder")
    }

    /// The installed tools by name.
    pub fn installed(&self) -> BTreeMap<String, Installed> {
        let path = self.dir.join("installed.toml");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return BTreeMap::new();
        };
        toml::from_str(&text).unwrap_or_else(|err| {
            log::error!("{} is damaged: {err}", path.display());
            BTreeMap::new()
        })
    }

    pub fn has_package(&self, tool: &str, version: &str) -> bool {
        self.package_dir(tool, version).join(PACKAGE_FILE).exists()
    }

    pub fn package(&self, tool: &str, version: &str) -> Result<Package> {
        let path = self.package_dir(tool, version).join(PACKAGE_FILE);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("couldn't read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("{} is damaged", path.display()))
    }

    /// Moves a complete package to its place.
    pub fn add_package(
        &self,
        tool: &str,
        version: &str,
        contents: &Path,
        package: &Package,
    ) -> Result<()> {
        std::fs::write(contents.join(PACKAGE_FILE), toml::to_string(package)?)?;
        let target = self.package_dir(tool, version);
        if target.exists() {
            // A program that runs can't be deleted on Windows, but it can be moved.
            let old = self.temp_dir()?.keep();
            std::fs::rename(&target, old.join("old"))?;
            std::fs::remove_dir_all(&old).ok();
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(contents, &target)
            .with_context(|| format!("couldn't move {tool} to {}", target.display()))
    }

    /// Uses a version of a tool, which must have a package, and keeps the last one to go back to.
    pub fn activate(&self, tool: &str, version: &str) -> Result<()> {
        let mut installed = self.installed();
        let old = installed.remove(tool);
        let previous = old.and_then(|old| {
            if old.version == version {
                old.previous
            } else {
                Some(old.version)
            }
        });
        let new = Installed {
            version: version.to_owned(),
            previous,
        };
        installed.insert(tool.to_owned(), new);
        self.apply(&installed)
    }

    /// Goes back to the version that was used before, and returns it.
    pub fn roll_back(&self, tool: &str) -> Result<String> {
        let _lock = self.lock()?;
        let previous = self
            .installed()
            .get(tool)
            .and_then(|installed| installed.previous.clone())
            .with_context(|| format!("there is no earlier version of {tool}"))?;
        self.activate(tool, &previous)?;
        Ok(previous)
    }

    pub fn remove(&self, tools: &[&str]) -> Result<()> {
        let _lock = self.lock()?;
        let mut installed = self.installed();
        installed.retain(|name, _| !tools.contains(&name.as_str()));
        self.apply(&installed)
    }

    /// Makes the scripts and packages match the tools that are used.
    fn apply(&self, installed: &BTreeMap<String, Installed>) -> Result<()> {
        let mut scripts = BTreeMap::new();
        for (tool, versions) in installed {
            let package = self.package(tool, &versions.version)?;
            for (name, command) in &package.commands {
                let script = self.script(tool, &versions.version, &package, command);
                scripts.insert(script_name(name), script);
            }
        }
        let bin = self.dir.join("bin");
        std::fs::create_dir_all(&bin)?;
        for (name, script) in &scripts {
            let path = bin.join(name);
            if std::fs::read_to_string(&path).is_ok_and(|old| old == *script) {
                continue;
            }
            let mut file = tempfile::NamedTempFile::new_in(&bin)?;
            std::io::Write::write_all(&mut file, script.as_bytes())?;
            crate::unpack::make_executable(file.path())?;
            file.persist(&path)
                .with_context(|| format!("couldn't write {}", path.display()))?;
        }
        write_atomically(
            &self.dir.join("installed.toml"),
            &toml::to_string(installed)?,
        )?;
        for entry in std::fs::read_dir(&bin)?.flatten() {
            if !scripts.contains_key(entry.file_name().to_string_lossy().as_ref()) {
                std::fs::remove_file(entry.path()).ok();
            }
        }
        self.remove_unused(installed);
        Ok(())
    }

    /// Removes packages that no tool uses. What can't be removed now, because it still runs, is
    /// removed the next time.
    fn remove_unused(&self, installed: &BTreeMap<String, Installed>) {
        let mut used = Vec::new();
        for (tool, versions) in installed {
            for version in std::iter::once(&versions.version).chain(&versions.previous) {
                used.push(self.package_dir(tool, version));
                if let Ok(package) = self.package(tool, version)
                    && let Some(runtime) = package.runtime
                {
                    used.push(self.package_dir(&runtime.tool, &runtime.version));
                }
            }
        }
        for tool in entries(&self.dir.join("packages")) {
            for version in entries(&tool) {
                if !used.contains(&version)
                    && let Err(err) = std::fs::remove_dir_all(&version)
                {
                    log::warn!("couldn't remove {}: {err}", version.display());
                }
            }
            // This fails if a version is left.
            std::fs::remove_dir(&tool).ok();
        }
    }

    /// Removes what is left of installations that were interrupted. The caller must hold the lock.
    pub fn clear_temp_dir(&self) {
        for entry in entries(&self.dir.join("tmp")) {
            std::fs::remove_dir_all(entry).ok();
        }
    }

    fn script(&self, tool: &str, version: &str, package: &Package, command: &Command) -> String {
        let dir = self.package_dir(tool, version);
        let file = dir.join(command.file(cfg!(windows)));
        let mut parts = Vec::new();
        match (&command.with, &package.runtime) {
            (Some(_), Some(runtime)) => {
                let dir = self.package_dir(&runtime.tool, &runtime.version);
                parts.push(quote(&dir.join(&runtime.run).to_string_lossy()));
            }
            (Some(with), None) => parts.push(quote(with)),
            (None, _) => {}
        }
        parts.extend(command.options.iter().map(|option| quote(option)));
        parts.push(quote(&file.to_string_lossy()));
        let command = parts.join(" ");
        if cfg!(windows) {
            format!("@echo off\r\n{command} %*\r\n")
        } else {
            format!("#!/bin/sh\nexec {command} \"$@\"\n")
        }
    }

    /// The bytes that all versions of a tool take, without what it runs on.
    pub fn size(&self, tool: &str) -> u64 {
        entries(&self.dir.join("packages").join(tool))
            .iter()
            .filter_map(|dir| {
                let version = dir.file_name()?.to_str()?;
                Some(self.package(tool, version).ok()?.size)
            })
            .sum()
    }

    /// The bytes that everything takes.
    pub fn total_size(&self) -> u64 {
        entries(&self.dir.join("packages"))
            .iter()
            .filter_map(|dir| Some(self.size(dir.file_name()?.to_str()?)))
            .sum()
    }
}

fn quote(text: &str) -> String {
    if cfg!(windows) {
        // Percent signs are replaced even inside of quotes.
        format!("\"{}\"", text.replace('/', "\\").replace('%', "%%"))
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

fn write_atomically(path: &Path, contents: &str) -> Result<()> {
    let dir = path.parent().context("a file needs a folder")?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut file, contents.as_bytes())?;
    file.persist(path)
        .with_context(|| format!("couldn't write {}", path.display()))?;
    Ok(())
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

/// The bytes that the files in a folder take.
pub fn size_on_disk(path: &Path) -> u64 {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            entries(path).iter().map(|entry| size_on_disk(entry)).sum()
        }
        Ok(metadata) => metadata.len(),
        Err(_) => 0,
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn command(run: &str, with: Option<&str>) -> Command {
        Command {
            run: run.to_owned(),
            run_windows: None,
            with: with.map(str::to_owned),
            options: Vec::new(),
        }
    }

    /// Adds a package with a single file and no command.
    fn add(store: &Store, tool: &str, version: &str, package: &Package) {
        let contents = store.temp_dir().unwrap();
        std::fs::write(contents.path().join("file"), version).unwrap();
        store
            .add_package(tool, version, &contents.keep(), package)
            .unwrap();
    }

    fn package(name: &str, runtime: Option<&str>) -> Package {
        let runtime = runtime.map(|version| Runtime {
            tool: "node".to_owned(),
            version: version.to_owned(),
            run: "bin/node".to_owned(),
        });
        let with = runtime.as_ref().map(|_| "node");
        Package {
            commands: BTreeMap::from([(name.to_owned(), command("run.js", with))]),
            size: 10,
            runtime,
        }
    }

    fn versions(store: &Store, tool: &str) -> Vec<String> {
        let mut versions: Vec<_> = entries(&store.dir.join("packages").join(tool))
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        versions.sort();
        versions
    }

    #[test]
    fn the_last_version_is_kept_to_go_back_to() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("it's here"));
        let bin = |name| store.dir.join("bin").join(script_name(name));
        for (version, node) in [("1", "10"), ("2", "10"), ("3", "11")] {
            add(&store, "node", node, &package("node", None));
            add(&store, "tool", version, &package("tool", Some(node)));
            store.activate("tool", version).unwrap();
        }
        assert_eq!(versions(&store, "tool"), ["2", "3"]);
        assert_eq!(versions(&store, "node"), ["10", "11"]);
        let script = std::fs::read_to_string(bin("tool")).unwrap();
        assert!(
            script.contains("11") && script.contains("run.js"),
            "{script}"
        );
        // A runtime isn't meant for the user.
        assert!(!bin("node").exists());

        assert_eq!(store.roll_back("tool").unwrap(), "2");
        let installed = &store.installed()["tool"];
        assert_eq!(installed.version, "2");
        assert_eq!(installed.previous.as_deref(), Some("3"));
        let script = std::fs::read_to_string(bin("tool")).unwrap();
        assert!(script.contains("10"), "{script}");

        // Installing the same version again doesn't forget the other one.
        add(&store, "tool", "2", &package("tool", Some("10")));
        store.activate("tool", "2").unwrap();
        assert_eq!(store.installed()["tool"].previous.as_deref(), Some("3"));

        assert_eq!(store.size("tool"), 20);
        assert_eq!(store.total_size(), 40);
        store.remove(&["tool"]).unwrap();
        assert!(store.installed().is_empty());
        assert!(!bin("tool").exists());
        assert_eq!(
            entries(&store.dir.join("packages")),
            [""; 0].map(PathBuf::from)
        );
        assert!(store.roll_back("tool").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn scripts_start_the_program_with_its_arguments() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("it's $here"));
        let contents = store.temp_dir().unwrap();
        let program = contents.path().join("run");
        std::fs::write(&program, "#!/bin/sh\nprintf '%s,' \"$@\"").unwrap();
        crate::unpack::make_executable(&program).unwrap();
        let package = Package {
            runtime: None,
            size: 0,
            commands: BTreeMap::from([("tool".to_owned(), command("run", None))]),
        };
        store
            .add_package("tool", "1", &contents.keep(), &package)
            .unwrap();
        store.activate("tool", "1").unwrap();
        let output = std::process::Command::new(store.dir.join("bin/tool"))
            .args(["a b", "$c", "it's"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "a b,$c,it's,");
    }
}
