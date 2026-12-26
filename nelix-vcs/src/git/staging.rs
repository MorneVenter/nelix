//! Reads and changes what is staged.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use gix::{
    Repository,
    bstr::{BString, ByteSlice},
    index::entry::{Mode, Stage},
};
use parking_lot::Mutex;

use super::{convert_to_worktree, find_file_in_commit, get_repo_dir, open_repo, program};
use crate::staging::{IndexChange, Versions};

/// Finds the text of a file that is staged, as it would be in the working tree. This is the text of
/// the last commit if nothing is staged. `None` if git doesn't know the file or it has conflicts.
pub fn get_staged_text(file: &Path, trust_full: bool) -> Result<Option<Vec<u8>>> {
    let file = gix::path::realpath(file).context("resolve symlinks")?;
    let repo = open_repo(get_repo_dir(&file)?, trust_full)?.to_thread_local();
    let path = path_in_repo(&repo, &file)?;
    staged_text(&repo, &path)
}

pub(super) fn path_in_repo(repo: &Repository, file: &Path) -> Result<BString> {
    let folder = repo.workdir().context("The repository has no files")?;
    let path = gix::path::into_bstr(file.strip_prefix(folder)?);
    Ok(gix::path::to_unix_separators_on_windows(path?).into_owned())
}

fn staged_text(repo: &Repository, path: &BString) -> Result<Option<Vec<u8>>> {
    let index = repo.index_or_empty()?;
    let Some(entry) = index.entry_by_path_and_stage(path.as_bstr(), Stage::Unconflicted) else {
        return Ok(None);
    };
    if !matches!(entry.mode, Mode::FILE | Mode::FILE_EXECUTABLE) {
        bail!("{path} is a link or a submodule");
    }
    let data = repo.find_object(entry.id)?.detach().data;
    convert_to_worktree(repo, path.as_bstr(), data).map(Some)
}

/// Lets `change` decide what to stage. This takes a while, so it can't be done where keys are
/// handled. The workspace has to be trusted.
pub fn change_index(
    file: &Path,
    change: impl FnOnce(Versions) -> Result<Option<IndexChange>>,
) -> Result<()> {
    // Each change starts from the result of the one before.
    static STAGING: Mutex<()> = Mutex::new(());
    let _staging = STAGING.lock();

    // The folder can be gone along with a deleted file.
    let file = gix::path::realpath(file).unwrap_or_else(|_| file.to_owned());
    let folder = file.ancestors().skip(1).find(|it| it.is_dir());
    let repo = open_repo(folder.context("The file has no folder")?, true)
        .context("The file isn't in a git repository")?
        .to_thread_local();
    let folder: PathBuf = repo
        .workdir()
        .context("The repository has no files")?
        .into();
    let path = path_in_repo(&repo, &file)?;

    let index = repo.index_or_empty()?;
    let mode = |stage| index.entry_by_path_and_stage(path.as_bstr(), stage);
    let conflict = [Stage::Ours, Stage::Theirs, Stage::Base]
        .into_iter()
        .find_map(mode);
    let known = mode(Stage::Unconflicted).or(conflict);
    let committed = match repo.head()?.is_unborn() {
        true => None,
        false => find_file_in_commit(&repo, &repo.head_commit()?, &file).ok(),
    };
    let committed = match committed {
        Some(id) => {
            let data = repo.find_object(id)?.detach().data;
            Some(convert_to_worktree(&repo, path.as_bstr(), data)?)
        }
        None => None,
    };
    let change = change(Versions {
        committed,
        staged: staged_text(&repo, &path)?,
        has_conflict: conflict.is_some(),
    })?;

    let follows_mode = repo.config_snapshot().boolean("core.fileMode");
    let mode = file_mode(&file)
        .filter(|_| follows_mode != Some(false))
        .or(known.map(|entry| entry.mode))
        .unwrap_or(Mode::FILE);
    let entry = match change {
        None => return Ok(()),
        Some(IndexChange::Reset) => {
            let path = gix::path::from_bstr(path.as_bstr())?;
            let args = ["reset", "--quiet", "--"].map(OsStr::new);
            let args = args.into_iter().chain([path.as_os_str()]);
            program::run(&folder, args, &[])?;
            return Ok(());
        }
        Some(IndexChange::Remove) => {
            let no_object = repo.object_hash().null();
            format!("0 {no_object}\t")
        }
        Some(IndexChange::Write(text)) => {
            let path = program::option("--path=", &*gix::path::from_bstr(path.as_bstr())?);
            let args = ["hash-object", "-w", "--stdin"].map(OsStr::new);
            let id = program::run(&folder, args.into_iter().chain([&*path]), &text)?;
            let id = id.to_str()?.trim();
            format!("{:o} {id}\t", mode.bits())
        }
    };
    // Unlike arguments, this can hold any path on each system. It replaces conflicts too.
    let entry = [entry.as_bytes(), path.as_slice(), b"\0"].concat();
    let args = ["update-index", "-z", "--index-info"].map(OsStr::new);
    program::run(&folder, args, &entry)?;
    Ok(())
}

/// The mode for a file on disk. `None` if there is none, or if the system can't tell.
fn file_mode(file: &Path) -> Option<Mode> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::metadata(file).ok()?.permissions();
        let is_executable = permissions.mode() & 0o100 != 0;
        Some(if is_executable {
            Mode::FILE_EXECUTABLE
        } else {
            Mode::FILE
        })
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        None
    }
}
