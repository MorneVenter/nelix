//! Runs the `git` program. Everything that only reads uses `gix` instead, so that it works without
//! git installed.
//!
//! A repository can make `git` start other programs, so its workspace has to be trusted.

use std::{
    ffi::{OsStr, OsString},
    io::{ErrorKind, Write},
    path::Path,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, bail};

/// Set while git runs a hook or an editor. They would lead to another repository or index.
const LOCAL_VARIABLES: [&str; 9] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_PREFIX",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_IMPLICIT_WORK_TREE",
];

/// Runs git in `folder` and returns what it writes to its output. This takes a while, so it can't
/// be done where keys are handled.
pub(super) fn run<'a>(
    folder: &Path,
    args: impl IntoIterator<Item = &'a OsStr>,
    input: &[u8],
) -> Result<Vec<u8>> {
    let Ok(program) = nelix_loader::tools::which("git") else {
        bail!("This needs the git program, which isn't installed or not in the PATH");
    };
    let mut command = Command::new(program);
    command
        .arg("-C")
        .arg(folder)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for variable in LOCAL_VARIABLES {
        command.env_remove(variable);
    }
    let mut process = command.spawn().context("Can't start the git program")?;
    // Closed when it goes out of scope, which tells git that this is all.
    let written = match process.stdin.take() {
        Some(mut stdin) => stdin.write_all(input),
        None => Ok(()),
    };
    let output = process
        .wait_with_output()
        .context("The git program was interrupted")?;
    if !output.status.success() {
        bail!("{}", explain(&String::from_utf8_lossy(&output.stderr)));
    }
    match written {
        // What git needs, it has read.
        Err(err) if err.kind() != ErrorKind::BrokenPipe => {
            Err(err).context("Can't pass the text to the git program")
        }
        _ => Ok(output.stdout),
    }
}

/// Puts what git says about a failure in one line.
fn explain(message: &str) -> String {
    if message.contains("index.lock") {
        return "Another program is changing the git repository. Try again when it is done, or \
                delete .git/index.lock if none is running"
            .into();
    }
    let lines = || message.lines().map(str::trim).filter(|it| !it.is_empty());
    let failure = |line: &&str| line.starts_with("fatal:") || line.starts_with("error:");
    match lines().find(failure).or_else(|| lines().next()) {
        Some(line) => format!("git failed: {}", line.trim_start_matches("fatal: ")),
        None => "git failed without saying why".into(),
    }
}

/// An argument such as `--path=name`.
pub(super) fn option(name: &str, value: &Path) -> OsString {
    let mut option = OsString::from(name);
    option.push(value);
    option
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn failures_are_explained_in_one_line() {
        assert_eq!(
            explain("warning: something\nfatal: not a git repository\n"),
            "git failed: not a git repository"
        );
        let locked = "fatal: Unable to create '/a/.git/index.lock': File exists.\n\nAnother git";
        assert!(explain(locked).starts_with("Another program"));
        assert_eq!(explain(""), "git failed without saying why");
    }
}
