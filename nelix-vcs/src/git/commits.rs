//! Finds out which commits changed a file.

use std::{
    collections::HashSet,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, Result, bail};
use gix::{
    ObjectId, Repository,
    bstr::{BStr, BString, ByteSlice},
    diff::{Rewrites, blob::Algorithm},
    error::ErrorExt,
    object::tree::diff::ChangeDetached,
    objs::{Data, Find, FindHeader, Header},
};

use super::{convert_to_worktree, get_repo_dir, open_repo, staging::path_in_repo};
use crate::{Commit, CommitDiff, FileVersion};

const RENAMES: Rewrites = Rewrites {
    copies: None,
    percentage: Some(0.5),
    limit: 1000,
    track_empty: false,
};

fn open(file: &Path, trust_full: bool) -> Result<(Repository, BString)> {
    let file = gix::path::realpath(file).unwrap_or_else(|_| file.to_owned());
    let mut repo = open_repo(get_repo_dir(&file)?, trust_full)
        .context("The file isn't in a git repository")?
        .to_thread_local();
    // The same trees are read again and again.
    repo.object_cache_size_if_unset(16 * 1024 * 1024);
    let path = path_in_repo(&repo, &file)?;
    Ok((repo, path))
}

/// The object store of a repository, which fails once the work is cancelled.
struct Cancelable<'a> {
    objects: &'a gix::OdbHandle,
    is_canceled: &'a AtomicBool,
}

impl Cancelable<'_> {
    fn check(&self) -> gix::Result<()> {
        if self.is_canceled.load(Ordering::Relaxed) {
            return Err(gix::error::message("canceled").raise_erased().into());
        }
        Ok(())
    }
}

impl Find for Cancelable<'_> {
    fn try_find<'a>(
        &self,
        id: &gix::oid,
        buffer: &'a mut Vec<u8>,
    ) -> gix::Result<Option<Data<'a>>> {
        self.check()?;
        self.objects.try_find(id, buffer)
    }
}

impl FindHeader for Cancelable<'_> {
    fn try_header(&self, id: &gix::oid) -> gix::Result<Option<Header>> {
        self.check()?;
        self.objects.try_header(id)
    }
}

/// Finds the commit that a line of a file comes from. The line counts from 0 in the text of the
/// last commit. This can take long.
pub fn blame(
    file: &Path,
    trust_full: bool,
    line: u32,
    is_canceled: &AtomicBool,
) -> Result<FileVersion> {
    let (repo, path) = open(file, trust_full)?;
    let head = repo.head_commit().context("There is no commit yet")?;
    let odb = Cancelable {
        objects: &repo.objects,
        is_canceled,
    };
    let options = gix::blame::Options {
        diff_algorithm: Algorithm::Histogram,
        ranges: gix::blame::BlameRanges::PartialFile(std::iter::once(line..line + 1).collect()),
        since: None,
        rewrites: Some(RENAMES),
        debug_track_path: false,
    };
    let outcome = gix::blame::file(
        odb,
        gix::blame::Start::Commit(head.id),
        repo.commit_graph_if_enabled()?,
        &mut repo.diff_resource_cache_for_tree_diff()?,
        path.as_bstr(),
        options,
    )?;
    let entry = outcome.entries.first().context("The line has no commit")?;
    let path = entry.source_file_name.as_ref().unwrap_or(&path);
    file_version(&repo, entry.commit_id, path.as_bstr())
}

fn file_version(repo: &Repository, id: ObjectId, path: &BStr) -> Result<FileVersion> {
    let commit = repo.find_commit(id)?;
    let author = commit.author()?;
    let message = commit.message()?;
    let one_line = |text: &BStr| text.to_str_lossy().trim().replace(char::is_control, " ");
    let date = author.time().map(|time| {
        time.format(gix::date::time::format::SHORT)
            .unwrap_or_default()
    });
    Ok(FileVersion {
        commit: Commit {
            id: id.to_string(),
            short_id: commit.short_id()?.to_string(),
            author: one_line(author.name),
            date: date.unwrap_or_default(),
            title: one_line(message.title),
            body: message
                .body
                .map(|body| body.to_str_lossy().trim().to_owned())
                .unwrap_or_default(),
        },
        path: gix::path::from_bstr(path)?.into_owned(),
    })
}

/// Finds the commits that changed a file, with the latest one first, and follows renames. Passes
/// each to `found` until that returns `false`. This can take long.
pub fn history(
    file: &Path,
    trust_full: bool,
    mut found: impl FnMut(FileVersion) -> bool,
) -> Result<()> {
    let (repo, path) = open(file, trust_full)?;
    let head = repo.head_commit().context("There is no commit yet")?;
    let blob = |id: ObjectId, path: &BStr| -> Result<Option<ObjectId>> {
        let tree = repo.find_commit(id)?.tree()?;
        let entry = tree.lookup_entry(path.split_str("/").map(ToOwned::to_owned))?;
        Ok(entry
            .filter(|it| it.mode().is_blob())
            .map(|it| it.object_id()))
    };
    if blob(head.id, path.as_bstr())?.is_none() {
        bail!("The file isn't in the last commit");
    }

    // The commits to look at, by time, and what the file is called there.
    let mut waiting = std::collections::BinaryHeap::new();
    waiting.push((head.time()?.seconds, head.id, path));
    let mut seen = HashSet::from([head.id]);
    while let Some((_, id, path)) = waiting.pop() {
        let here = blob(id, path.as_bstr())?;
        let mut parents = Vec::new();
        for parent in repo.find_commit(id)?.parent_ids() {
            let parent = parent.detach();
            // The history of a shallow clone ends somewhere.
            if repo.find_commit(parent).is_ok() {
                parents.push((parent, blob(parent, path.as_bstr())?));
            }
        }
        let next = match parents.iter().find(|(_, there)| *there == here) {
            // A merge that took over one side changed nothing itself.
            Some((parent, _)) => vec![(*parent, path)],
            None => {
                if !found(file_version(&repo, id, path.as_bstr())?) {
                    return Ok(());
                }
                let mut next = Vec::new();
                for (parent, there) in parents {
                    let path = match there {
                        Some(_) => Some(path.clone()),
                        None => name_before(&repo, parent, id, path.as_bstr())?,
                    };
                    next.extend(path.map(|path| (parent, path)));
                }
                next
            }
        };
        for (parent, path) in next {
            if seen.insert(parent) {
                let time = repo.find_commit(parent)?.time()?.seconds;
                waiting.push((time, parent, path));
            }
        }
    }
    Ok(())
}

/// What a file was called in the parent of the commit that has it under a new name. `None` if the
/// commit added the file.
fn name_before(
    repo: &Repository,
    parent: ObjectId,
    commit: ObjectId,
    path: &BStr,
) -> Result<Option<BString>> {
    let old = repo.find_commit(parent)?.tree()?;
    let new = repo.find_commit(commit)?.tree()?;
    let options = gix::diff::Options::default().with_rewrites(Some(RENAMES));
    let changes = repo.diff_tree_to_tree(&old, &new, options)?;
    Ok(changes.into_iter().find_map(|change| match change {
        ChangeDetached::Rewrite {
            source_location,
            location,
            ..
        } if location == path => Some(source_location),
        _ => None,
    }))
}

/// Reads the text that a file had in a commit.
pub fn text_in_commit(file: &Path, trust_full: bool, version: &FileVersion) -> Result<Vec<u8>> {
    let (repo, _) = open(file, trust_full)?;
    let id = ObjectId::from_hex(version.commit.id.as_bytes())?;
    let path = gix::path::into_bstr(version.path.as_path())?;
    let path = gix::path::to_unix_separators_on_windows(path);
    text(&repo, id, path.as_ref())?.context("The file isn't in this commit")
}

/// Finds out what a commit did to a file. A merge is compared with the branch it was made on.
pub fn commit_diff(file: &Path, trust_full: bool, version: &FileVersion) -> Result<CommitDiff> {
    let after = text_in_commit(file, trust_full, version)?;
    let (repo, _) = open(file, trust_full)?;
    let id = ObjectId::from_hex(version.commit.id.as_bytes())?;
    let path = gix::path::into_bstr(version.path.as_path())?;
    let path = gix::path::to_unix_separators_on_windows(path);
    let parent = repo.find_commit(id)?.parent_ids().next();
    let parent = parent.map(gix::Id::detach);
    let before = match parent.filter(|it| repo.find_commit(*it).is_ok()) {
        None => None,
        Some(parent) => match text(&repo, parent, path.as_ref())? {
            Some(before) => Some(before),
            None => match name_before(&repo, parent, id, path.as_ref())? {
                Some(path) => text(&repo, parent, path.as_bstr())?,
                None => None,
            },
        },
    };
    Ok(CommitDiff { before, after })
}

fn text(repo: &Repository, commit: ObjectId, path: &BStr) -> Result<Option<Vec<u8>>> {
    let tree = repo.find_commit(commit)?.tree()?;
    let entry = tree.lookup_entry(path.split_str("/").map(ToOwned::to_owned))?;
    let Some(entry) = entry.filter(|it| it.mode().is_blob()) else {
        return Ok(None);
    };
    let data = entry.object()?.detach().data;
    convert_to_worktree(repo, path, data).map(Some)
}
