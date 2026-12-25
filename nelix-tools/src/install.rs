//! Downloads tools and adds them to the store.

use std::sync::{Mutex, atomic::AtomicI64, atomic::Ordering};

use anyhow::Context as _;

use crate::{
    Cancel, List, Platform, Result, Store, Tool,
    download::{Checksum, download},
    go, npm,
    store::{Package, Runtime, size_on_disk},
    unpack,
};

/// How far the installation is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub tool: String,
    pub stage: Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Another Nelix may be installing something.
    Waiting,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Unpacking,
    Building,
}

pub struct Installer<'a> {
    pub list: &'a List,
    pub store: Store,
    pub platform: Platform,
    pub cancel: Cancel,
    pub progress: &'a (dyn Fn(Progress) + Sync),
}

impl Installer<'_> {
    /// Installs the current versions of tools. The ones that are there already are left alone. If
    /// one fails, the ones before it stay.
    pub fn install(&self, tools: &[&str]) -> Result<()> {
        let tools = tools
            .iter()
            .map(|name| {
                self.list
                    .tool(name)
                    .with_context(|| format!("unknown tool {name}"))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        // Find out about problems before anything is downloaded.
        for tool in &tools {
            self.list.check(tool, &self.platform)?;
            self.list.check_versions(tool)?;
        }
        if let Some(tool) = tools.first() {
            self.report(tool, Stage::Waiting);
        }
        let _lock = self.store.lock()?;
        self.store.clear_temp_dir();
        for tool in tools {
            self.install_tool(tool)?;
        }
        Ok(())
    }

    fn install_tool(&self, tool: &Tool) -> Result<()> {
        let installed = self.store.installed();
        let is_current = installed
            .get(&tool.name)
            .is_some_and(|installed| installed.version == tool.version);
        if is_current && self.has_package(tool) {
            return Ok(());
        }
        let runtime = self.list.runtime_of(tool);
        if let Some(runtime) = runtime
            && !self.has_package(runtime)
        {
            self.add(runtime, None)?;
        }
        if !self.has_package(tool) {
            self.add(tool, runtime)?;
        }
        self.store.activate(&tool.name, &tool.version)?;
        Ok(())
    }

    fn has_package(&self, tool: &Tool) -> bool {
        let Ok(package) = self.store.package(&tool.name, &tool.version) else {
            return false;
        };
        package
            .runtime
            .is_none_or(|runtime| self.store.package(&runtime.tool, &runtime.version).is_ok())
    }

    fn report(&self, tool: &Tool, stage: Stage) {
        (self.progress)(Progress {
            tool: tool.name.clone(),
            stage,
        });
    }

    fn add(&self, tool: &Tool, runtime: Option<&Tool>) -> Result<()> {
        let temp_dir = self.store.temp_dir()?;
        let contents = temp_dir.path().join("contents");
        std::fs::create_dir(&contents).context("couldn't create a folder")?;

        let total = tool.download_size(&self.platform);
        let received = AtomicI64::new(0);
        let last_shown = Mutex::new(None);
        let progress = |bytes: i64| {
            let received = received.fetch_add(bytes, Ordering::Relaxed) + bytes;
            // Reporting every few bytes would be a lot of work for nothing.
            let step = received >> 18;
            if last_shown.lock().unwrap().replace(step) != Some(step) {
                let received = received.max(0).unsigned_abs();
                self.report(tool, Stage::Downloading { received, total });
            }
        };
        progress(0);

        if tool.npm {
            npm::install(tool, &self.platform, &contents, &self.cancel, &progress)?;
        } else if let Some(package) = &tool.go {
            self.report(tool, Stage::Building);
            go::build(tool, package, &contents, &self.cancel)?;
        } else {
            let source = tool
                .download(&self.platform)
                .with_context(|| format!("there is no build of {} for this computer", tool.name))?;
            let url = tool.url(source);
            let archive = temp_dir.path().join("archive");
            let checksum = Checksum::Sha256(&source.sha256);
            download(&url, checksum, &archive, &self.cancel, &progress)?;
            self.report(tool, Stage::Unpacking);
            unpack::unpack(&archive, &url, &contents, &self.program(tool))?;
        }
        self.cancel.check()?;

        for command in tool.commands.values() {
            let file = contents.join(command.file(self.is_windows()));
            unpack::make_executable(&file)
                .with_context(|| format!("the package of {} has no {}", tool.name, command.run))?;
        }
        let package = Package {
            runtime: runtime.map(|runtime| Runtime {
                tool: runtime.name.clone(),
                version: runtime.version.clone(),
                run: self.program(runtime),
            }),
            size: size_on_disk(&contents),
            commands: tool.commands.clone(),
        };
        self.store
            .add_package(&tool.name, &tool.version, &contents, &package)?;
        Ok(())
    }

    /// The file of the first command.
    fn program(&self, tool: &Tool) -> String {
        let command = tool.commands.values().next();
        command.map_or_else(String::new, |command| command.file(self.is_windows()))
    }

    fn is_windows(&self) -> bool {
        self.platform.os == "windows"
    }
}
