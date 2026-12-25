//! Finds language servers, formatters and linters, including the ones that Nelix installed.
//!
//! The installer in `nelix-tools` puts a small script for each command in [`bin_dir`]. A command
//! that is configured as a path is used as it is. Otherwise the copy that Nelix installed is
//! preferred to the one of the system.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use nelix_stdx::env::ExecutableNotFoundError;

static TOOLS_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Uses another folder than `tools` in the data directory. Tests need this.
pub fn initialize_dir(dir: PathBuf) {
    TOOLS_DIR.set(dir).ok();
}

/// The folder that holds everything Nelix installs. It isn't in the cache directory, because
/// cleaning up would delete the tools.
pub fn dir() -> PathBuf {
    TOOLS_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| crate::data_dir().join("tools"))
}

pub fn bin_dir() -> PathBuf {
    dir().join("bin")
}

/// Finds a command, preferring the copy that Nelix installed.
pub fn which(command: &str) -> Result<PathBuf, ExecutableNotFoundError> {
    installed(command).map_or_else(|| nelix_stdx::env::which(command), Ok)
}

/// The command that Nelix installed under this name.
pub fn installed(command: &str) -> Option<PathBuf> {
    installed_in(&bin_dir(), command)
}

fn installed_in(bin_dir: &Path, command: &str) -> Option<PathBuf> {
    // Anything that isn't just a name was chosen by the user.
    if Path::new(command).file_name()? != command {
        return None;
    }
    let path = bin_dir.join(script_name(command));
    path.is_file().then_some(path)
}

/// The file name of the script that starts a command.
pub fn script_name(command: &str) -> String {
    if cfg!(windows) {
        format!("{command}.cmd")
    } else {
        command.to_owned()
    }
}

/// `PATH` for a language server, so that it finds the installed tools that it uses itself. `None`
/// if nothing is installed.
pub fn search_path() -> Option<OsString> {
    let bin_dir = bin_dir();
    if !bin_dir.is_dir() {
        return None;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(bin_dir).chain(std::env::split_paths(&path));
    std::env::join_paths(dirs).ok()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn only_plain_names_are_looked_up() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join(script_name("some-server"));
        std::fs::write(&script, "").unwrap();
        assert_eq!(installed_in(dir.path(), "some-server"), Some(script));
        for command in [
            "other-server",
            "./some-server",
            "/bin/some-server",
            "",
            "..",
        ] {
            assert_eq!(installed_in(dir.path(), command), None, "{command}");
        }
    }
}
