//! Builds packages with the Go of the user. The lock files fix the versions of everything that
//! goes into them.

use std::{
    fs::File,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context as _, anyhow};

use crate::{Cancel, Result, Tool};

/// The `go.mod` and the `go.sum` of a tool.
pub fn lock(tool: &Tool) -> anyhow::Result<(&'static str, &'static str)> {
    match tool.name.as_str() {
        "gopls" => Ok((
            include_str!("../locks/gopls/go.mod"),
            include_str!("../locks/gopls/go.sum"),
        )),
        name => Err(anyhow!("there is no lock file for {name}")),
    }
}

pub fn build(tool: &Tool, package: &str, target: &Path, cancel: &Cancel) -> Result<()> {
    let (go_mod, go_sum) = lock(tool)?;
    let module = tempfile::tempdir_in(target).context("couldn't create a folder")?;
    let write = |name: &str, contents: &str| {
        let path = module.path().join(name);
        std::fs::write(&path, contents).with_context(|| format!("couldn't write {name}"))
    };
    write("go.mod", go_mod)?;
    write("go.sum", go_sum)?;
    let errors = module.path().join("errors");
    let go = nelix_stdx::env::which("go").context("Go isn't installed")?;
    let mut child = Command::new(go)
        .args(["build", "-mod=readonly", "-trimpath", "-o"])
        .arg(target)
        .arg(package)
        .current_dir(module.path())
        // What the user set for their own projects can keep this from building.
        .env("GOFLAGS", "")
        .env("GOWORK", "off")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&errors).context("couldn't create a file")?)
        .spawn()
        .context("couldn't start Go")?;
    let status = loop {
        if let Some(status) = child.try_wait().context("couldn't wait for Go")? {
            break status;
        }
        if let Err(err) = cancel.check() {
            child.kill().ok();
            child.wait().ok();
            return Err(err);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let errors = std::fs::read_to_string(errors).unwrap_or_default();
        log::error!("building {package} failed: {errors}");
        let last = errors
            .lines()
            .last()
            .unwrap_or("Go gave no reason")
            .to_owned();
        return Err(anyhow!("Go couldn't build {}: {last}", tool.name).into());
    }
    Ok(())
}
