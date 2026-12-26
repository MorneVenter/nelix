use anyhow::{Context, Result, bail};
use arc_swap::ArcSwap;
use gix::filter::plumbing::{driver::apply::Delay, pipeline::convert::to_worktree};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

use gix::bstr::BStr;
use gix::objs::tree::EntryKind;
use gix::{Commit, ObjectId, Repository, ThreadSafeRepository};

use crate::FileChange;

mod commits;
mod program;
mod staging;
mod status;

pub use commits::{blame, commit_diff, history, text_in_commit};
pub use staging::{change_index, get_staged_text};

#[cfg(test)]
mod test;

#[inline]
fn get_repo_dir(file: &Path) -> Result<&Path> {
    file.parent().context("file has no parent directory")
}

pub fn get_diff_base(file: &Path, trust_full: bool) -> Result<Vec<u8>> {
    debug_assert!(!file.exists() || file.is_file());
    debug_assert!(file.is_absolute());
    let file = gix::path::realpath(file).context("resolve symlinks")?;

    let repo_dir = get_repo_dir(&file)?;
    let repo = open_repo(repo_dir, trust_full)
        .context("failed to open git repo")?
        .to_thread_local();
    let head = repo.head_commit()?;
    let file_oid = find_file_in_commit(&repo, &head, &file)?;

    let data = repo.find_object(file_oid)?.detach().data;
    let Some(work_dir) = repo.workdir() else {
        return Ok(data);
    };
    let path = gix::path::into_bstr(file.strip_prefix(work_dir)?)?;
    let path = gix::path::to_unix_separators_on_windows(path);
    convert_to_worktree(&repo, path.as_ref(), data)
}

/// Turns the data of a git object into what git would make out of it in the working tree. This
/// applies the user's git config or attributes, like crlf conversions.
///
/// The whole filter pipeline still runs in untrusted (`Trust::Reduced`) mode so built-in
/// conversions like autocrlf keep working, but gix drops `filter.*.clean` / `filter.*.smudge`
/// drivers defined in untrusted (repository-local) config, so those external programs are not
/// executed unless the workspace was explicitly trusted. This relies on `open_repo` forcing the
/// trust level instead of letting gix re-derive it from `.git` ownership; see the note there.
fn convert_to_worktree(repo: &Repository, path: &BStr, data: Vec<u8>) -> Result<Vec<u8>> {
    let (mut pipeline, _) = repo.filter_pipeline(None)?;
    let options = to_worktree::Options {
        can_delay: Delay::Forbid,
        ..Default::default()
    };
    let mut converted = pipeline.convert_to_worktree(&data, path, options)?;
    let mut text = Vec::with_capacity(data.len());
    converted.read_to_end(&mut text)?;
    drop(converted);
    Ok(text)
}

pub fn get_current_head_name(file: &Path, trust_full: bool) -> Result<Arc<ArcSwap<Box<str>>>> {
    debug_assert!(!file.exists() || file.is_file());
    debug_assert!(file.is_absolute());
    let file = gix::path::realpath(file).context("resolve symlinks")?;

    let repo_dir = get_repo_dir(&file)?;
    let repo = open_repo(repo_dir, trust_full)
        .context("failed to open git repo")?
        .to_thread_local();
    let head_ref = repo.head_ref()?;
    let head_commit = repo.head_commit()?;

    let name = match head_ref {
        Some(reference) => reference.name().shorten().to_string(),
        None => head_commit.id.to_hex_with_len(8).to_string(),
    };

    Ok(Arc::new(ArcSwap::from_pointee(name.into_boxed_str())))
}

pub fn get_head_files(file: &Path, trust_full: bool) -> Result<Vec<PathBuf>> {
    // The file itself can be deleted, but still be part of the repository.
    let file = gix::path::realpath(file).unwrap_or_else(|_| file.to_owned());
    let repo = open_repo(get_repo_dir(&file)?, trust_full)?.to_thread_local();
    // These differ in a linked worktree.
    let (own, common) = (repo.git_dir(), repo.common_dir());
    let mut files = vec![
        own.join("HEAD"),
        // Tells what is staged.
        own.join("index"),
        // Changes with every commit, however the repository stores its branches.
        own.join("logs").join("HEAD"),
        common.join("packed-refs"),
    ];
    if let Some(branch) = repo.head_name()? {
        files.push(common.join(gix::path::from_bstr(branch.as_bstr())?));
    }
    Ok(files.iter().map(nelix_stdx::path::normalize).collect())
}

pub fn for_each_changed_file(
    cwd: &Path,
    trust_full: bool,
    f: impl Fn(Result<FileChange>) -> bool,
) -> Result<()> {
    status::status(&open_repo(cwd, trust_full)?.to_thread_local(), f)
}

fn open_repo(path: &Path, trust_full: bool) -> Result<ThreadSafeRepository> {
    // `trust_full` is the workspace-trust decision made by the caller, and it must be the
    // authority on the gix trust level. gix's own discovery (`discover_*`) ignores a
    // caller-supplied trust level: it always re-derives trust from `.git` ownership, so a malicious
    // `.git/config` in a user-owned directory would be opened as `Trust::Full` regardless of our
    // gate. Worse, the GIT_DIR-environment branch of that discovery panics because it never sets a
    // trust level at all. So we split discovery from opening: find the repository path ourselves,
    // then open it with `with_enforced_trust(trust)`, which skips gix's ownership check. Don't use
    // `with_trust`: `safe.directory` could still raise the level that sets. Under
    // `Trust::Reduced`, gix then refuses to honor untrusted repository-local config such as
    // `filter.*` smudge/clean drivers.

    let trust = if trust_full {
        gix::sec::Trust::Full
    } else {
        gix::sec::Trust::Reduced
    };

    let discover_options = gix::discover::upwards::Options {
        dot_git_only: true,
        ..Default::default()
    };
    let (repo_path, _trust_from_ownership) = gix::discover::upwards_opts(path, discover_options)
        .context("failed to discover git repo")?;
    let (git_dir, _work_dir) = repo_path.into_repository_and_work_tree_directories();

    // A repository opened with one trust level must never be returned for the other.
    let key = (git_dir, trust_full);
    if let Some(open) = OPEN_REPOS.lock().get(&key)
        && open.config == ConfigVersion::of(&open.repo)
    {
        return Ok(open.repo.clone());
    }

    // On Windows various configuration options are bundled as part of the git installation. The
    // lookup is expensive; only do it there.
    let config = gix::open::permissions::Config {
        system: true,
        git: true,
        user: true,
        env: true,
        includes: true,
        git_binary: cfg!(windows),
    };

    let permissions = gix::open::Permissions {
        config,
        ..gix::open::Permissions::default_for_level(trust)
    };

    let options = gix::open::Options::default()
        .permissions(permissions)
        // `git_dir` is the discovered `.git` directory (or a linked-worktree git dir), so open it
        // as-is rather than letting gix append `.git` again.
        .open_path_as_is(true)
        .with_enforced_trust(trust);

    let repo = ThreadSafeRepository::open_opts(&key.0, options)?;
    let open = OpenRepo {
        config: ConfigVersion::of(&repo),
        repo: repo.clone(),
    };
    OPEN_REPOS.lock().insert(key, open);
    Ok(repo)
}

/// Repositories by git directory and whether they are trusted. Opening one reads all of its
/// configuration, which is slow to repeat for every file. Commits and branches are always read
/// from disk, so only a changed configuration makes an entry outdated.
static OPEN_REPOS: LazyLock<Mutex<HashMap<(PathBuf, bool), OpenRepo>>> =
    LazyLock::new(Mutex::default);

struct OpenRepo {
    repo: ThreadSafeRepository,
    config: ConfigVersion,
}

/// Tells whether a repository's own configuration file has changed.
#[derive(PartialEq)]
struct ConfigVersion(Option<(SystemTime, u64)>);

impl ConfigVersion {
    fn of(repo: &ThreadSafeRepository) -> Self {
        let version = std::fs::metadata(repo.to_thread_local().common_dir().join("config"))
            .and_then(|metadata| Ok((metadata.modified()?, metadata.len())));
        Self(version.ok())
    }
}

/// Finds the object that contains the contents of a file at a specific commit.
fn find_file_in_commit(repo: &Repository, commit: &Commit, file: &Path) -> Result<ObjectId> {
    let repo_dir = repo.workdir().context("repo has no worktree")?;
    let rel_path = file.strip_prefix(repo_dir)?;
    let tree = commit.tree()?;
    let tree_entry = tree
        .lookup_entry_by_path(rel_path)?
        .context("file is untracked")?;
    match tree_entry.mode().kind() {
        // not a file, everything is new, do not show diff
        mode @ (EntryKind::Tree | EntryKind::Commit | EntryKind::Link) => {
            bail!("entry at {} is not a file but a {mode:?}", file.display())
        }
        // found a file
        EntryKind::Blob | EntryKind::BlobExecutable => Ok(tree_entry.object_id()),
    }
}
