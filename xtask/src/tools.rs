//! Keeps the list of tools in `nelix-tools` up to date.

mod check;

use std::{
    collections::BTreeMap,
    path::Path,
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use nelix_tools::{List, Tool};
use toml_edit::{DocumentMut, value};

pub use check::check;

use crate::{DynError, path::project_root};

/// How many files are downloaded at the same time.
const DOWNLOADS: usize = 8;

/// Fills in the checksums, sizes and lock files of tools.
pub fn update(names: &[String]) -> Result<(), DynError> {
    let dir = project_root().join("nelix-tools");
    let path = dir.join("tools.toml");
    // The list in the program may be older than the file.
    let text = std::fs::read_to_string(&path)?;
    let list: List = toml::from_str(&text).map_err(|err| err.to_string())?;
    let mut document: DocumentMut = text.parse()?;
    let tools: Vec<_> = selected(&list, names)?;

    let mut urls = Vec::new();
    for tool in &tools {
        let locks = dir.join("locks").join(&tool.name);
        if tool.npm {
            update_npm_lock(tool, &locks)?;
            let lock = std::fs::read_to_string(locks.join("package-lock.json"))?;
            let lock: nelix_tools::Lock = serde_json::from_str(&lock)?;
            urls.extend(
                lock.packages()
                    .map(|(_, package)| (tool.name.as_str(), None, package.resolved.clone())),
            );
        } else if let Some(package) = &tool.go {
            update_go_lock(tool, package, &locks)?;
        }
        for (platform, download) in &tool.downloads {
            urls.push((&tool.name, Some(platform.as_str()), tool.url(download)));
        }
    }
    println!("Downloading {} files", urls.len());
    let hashes = hash_all(&urls)?;

    let entries = document["tool"]
        .as_array_of_tables_mut()
        .ok_or("tools.toml has no tools")?;
    for entry in entries.iter_mut() {
        let Some(tool) = tools
            .iter()
            .find(|tool| entry["name"].as_str() == Some(&tool.name))
        else {
            continue;
        };
        let mut total = 0;
        for ((name, platform, _), (sha256, size)) in urls.iter().zip(&hashes) {
            if *name != tool.name {
                continue;
            }
            total += size;
            if let Some(platform) = platform {
                let download = &mut entry["downloads"][platform];
                download["sha256"] = value(sha256);
                download["size"] = value(i64::try_from(*size)?);
            }
        }
        if tool.npm {
            entry["size"] = value(i64::try_from(total)?);
        }
        println!("{} {}", tool.name, tool.version);
    }
    std::fs::write(path, document.to_string())?;
    Ok(())
}

fn selected<'a>(list: &'a List, names: &[String]) -> Result<Vec<&'a Tool>, DynError> {
    if names.is_empty() {
        return Ok(list.tools.iter().collect());
    }
    names
        .iter()
        .map(|name| {
            Ok(list
                .tool(name)
                .ok_or_else(|| format!("unknown tool {name}"))?)
        })
        .collect()
}

fn hash_all(urls: &[(&str, Option<&str>, String)]) -> Result<Vec<(String, u64)>, DynError> {
    let next = AtomicUsize::new(0);
    let hashes = Mutex::new(BTreeMap::new());
    thread::scope(|scope| {
        for _ in 0..DOWNLOADS {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some((_, _, url)) = urls.get(index) else {
                        break;
                    };
                    let hash = nelix_tools::hash_download(url);
                    hashes.lock().unwrap().insert(index, hash);
                }
            });
        }
    });
    let hashes = hashes.into_inner()?.into_values();
    Ok(hashes.collect::<Result<_, _>>()?)
}

fn update_npm_lock(tool: &Tool, dir: &Path) -> Result<(), DynError> {
    let path = dir.join("package.json");
    let mut package: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let command = tool.commands.values().next().ok_or("no command")?;
    let mut parts = command.run.split('/').skip(1);
    let mut name = parts.next().unwrap_or_default().to_owned();
    if name.starts_with('@') {
        name = format!("{name}/{}", parts.next().unwrap_or_default());
    }
    package["dependencies"][name] = tool.version.clone().into();
    std::fs::write(&path, serde_json::to_string_pretty(&package)? + "\n")?;
    std::fs::remove_file(dir.join("package-lock.json")).ok();
    run(Command::new("npm")
        .args(["install", "--package-lock-only", "--ignore-scripts"])
        .args(["--no-audit", "--no-fund"])
        .current_dir(dir))
}

fn update_go_lock(tool: &Tool, package: &str, dir: &Path) -> Result<(), DynError> {
    let module = tempfile::tempdir()?;
    let go = |args: &[&str]| run(Command::new("go").args(args).current_dir(module.path()));
    go(&["mod", "init", "nelix-tools"])?;
    go(&["get", "-tool", &format!("{package}@v{}", tool.version)])?;
    for file in ["go.mod", "go.sum"] {
        std::fs::copy(module.path().join(file), dir.join(file))?;
    }
    Ok(())
}

fn run(command: &mut Command) -> Result<(), DynError> {
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{command:?} failed").into());
    }
    Ok(())
}
