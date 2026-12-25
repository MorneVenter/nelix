//! Installs packages of npm without npm. The lock file says which packages belong together, where
//! they go and what they must contain. Their install scripts are not run.

use std::{
    collections::BTreeMap,
    path::{Component, Path},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use anyhow::{Context as _, anyhow};
use serde::Deserialize;

use crate::{
    Cancel, Platform, Result, Tool,
    download::{Checksum, download},
    unpack,
};

/// How many packages are downloaded at the same time.
const DOWNLOADS: usize = 8;

/// A `package-lock.json`.
#[derive(Debug, Deserialize)]
pub struct Lock {
    packages: BTreeMap<String, Package>,
}

#[derive(Debug, Deserialize)]
pub struct Package {
    #[serde(default)]
    pub resolved: String,
    #[serde(default)]
    integrity: String,
    #[serde(default)]
    os: Vec<String>,
    #[serde(default)]
    cpu: Vec<String>,
}

fn lock_file(tool: &str) -> Option<&'static str> {
    macro_rules! locks {
        ($($name:literal),* $(,)?) => {
            match tool {
                $($name => Some(include_str!(concat!("../locks/", $name, "/package-lock.json"))),)*
                _ => None,
            }
        };
    }
    locks![
        "basedpyright",
        "bash-language-server",
        "prettier",
        "typescript-language-server",
        "vscode-langservers",
        "yaml-language-server",
    ]
}

impl Lock {
    pub fn of(tool: &Tool) -> anyhow::Result<Self> {
        let lock = lock_file(&tool.name)
            .with_context(|| format!("there is no lock file for {}", tool.name))?;
        serde_json::from_str(lock).with_context(|| format!("the lock file of {}", tool.name))
    }

    /// The folders of the packages and what goes there.
    pub fn packages(&self) -> impl Iterator<Item = (&str, &Package)> {
        self.packages
            .iter()
            // The package without a name only lists the others.
            .filter(|(path, _)| !path.is_empty())
            .map(|(path, package)| (path.as_str(), package))
    }
}

impl Package {
    pub fn is_for(&self, platform: &Platform) -> bool {
        let os = match platform.os {
            "macos" => "darwin",
            "windows" => "win32",
            os => os,
        };
        let cpu = match platform.arch {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            arch => arch,
        };
        matches(&self.os, os) && matches(&self.cpu, cpu)
    }
}

/// npm allows either a list of names or a list of names with `!` that are left out.
fn matches(names: &[String], name: &str) -> bool {
    let is_excluded = |other: &String| other.strip_prefix('!') == Some(name);
    let mut allowed = names
        .iter()
        .filter(|name| !name.starts_with('!'))
        .peekable();
    !names.iter().any(is_excluded) && (allowed.peek().is_none() || allowed.any(|n| n == name))
}

/// Puts the packages of a tool in `target`.
pub fn install(
    tool: &Tool,
    platform: &Platform,
    target: &Path,
    cancel: &Cancel,
    progress: &(dyn Fn(i64) + Sync),
) -> Result<()> {
    let lock = Lock::of(tool)?;
    let packages: Vec<_> = lock
        .packages()
        .filter(|(_, package)| package.is_for(platform))
        .collect();
    let next = AtomicUsize::new(0);
    let failure = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..DOWNLOADS {
            scope.spawn(|| {
                while let Some((path, package)) = packages.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    if let Err(err) = install_package(path, package, target, cancel, progress) {
                        // The others don't need to go on.
                        next.store(packages.len(), Ordering::Relaxed);
                        failure.lock().unwrap().get_or_insert(err);
                    }
                }
            });
        }
    });
    failure.into_inner().unwrap().map_or(Ok(()), Err)
}

fn install_package(
    path: &str,
    package: &Package,
    target: &Path,
    cancel: &Cancel,
    progress: &(dyn Fn(i64) + Sync),
) -> Result<()> {
    let is_inside = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if !is_inside {
        return Err(anyhow!("{path} is outside of the package").into());
    }
    let archive = tempfile::NamedTempFile::new_in(target).context("couldn't create a file")?;
    let checksum = Checksum::Integrity(&package.integrity);
    download(
        &package.resolved,
        checksum,
        archive.path(),
        cancel,
        progress,
    )?;
    // Another package may be in a folder inside of this one already.
    let staging = tempfile::tempdir_in(target).context("couldn't create a folder")?;
    let unpacked = staging.path().join("package");
    unpack::unpack(archive.path(), &package.resolved, &unpacked, "")?;
    move_into(&unpacked, &target.join(path)).with_context(|| format!("couldn't install {path}"))?;
    Ok(())
}

fn move_into(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = target.join(entry.file_name());
        if entry.file_type()?.is_dir() && target.exists() {
            move_into(&entry.path(), &target)?;
        } else {
            std::fs::rename(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn packages_for_other_systems_are_left_out() {
        let matches = |names: &[&str], name| {
            let names: Vec<_> = names.iter().map(ToString::to_string).collect();
            super::matches(&names, name)
        };
        assert!(matches(&[], "linux"));
        assert!(matches(&["darwin", "linux"], "linux"));
        assert!(!matches(&["darwin"], "linux"));
        assert!(matches(&["!win32"], "linux"));
        assert!(!matches(&["!linux"], "linux"));
    }

    #[test]
    fn every_package_comes_from_the_registry_with_a_checksum() {
        for tool in crate::List::get().tools.iter().filter(|tool| tool.npm) {
            for (path, package) in Lock::of(tool).unwrap().packages() {
                let url = &package.resolved;
                assert!(url.starts_with("https://registry.npmjs.org/"), "{path}");
                assert!(package.integrity.starts_with("sha512-"), "{path}");
            }
        }
    }

    #[test]
    fn a_package_can_be_installed_around_another() {
        let dir = tempfile::tempdir().unwrap();
        let (new, target) = (dir.path().join("new"), dir.path().join("target"));
        std::fs::create_dir_all(new.join("node_modules/a")).unwrap();
        std::fs::write(new.join("index.js"), "").unwrap();
        std::fs::create_dir_all(target.join("node_modules/b")).unwrap();
        move_into(&new, &target).unwrap();
        for path in ["index.js", "node_modules/a", "node_modules/b"] {
            assert!(target.join(path).exists(), "{path}");
        }
    }
}
