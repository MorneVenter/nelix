use std::path::Path;

use anyhow::Result;
use gix::{
    Repository,
    bstr::ByteSlice,
    diff::{Rewrites, index::Change as StagedChange},
    dir::entry::Status,
    index::entry::Flags,
    status::{
        Item, UntrackedFiles, index_worktree,
        plumbing::index_as_worktree::{Change, EntryStatus},
        tree_index::TrackRenames,
    },
};

use crate::{FileChange, status::ChangeKind};

/// Emulates the result of running `git status` from the command line.
pub(super) fn status(repo: &Repository, f: impl Fn(Result<FileChange>) -> bool) -> Result<()> {
    let work_dir = repo
        .workdir()
        .ok_or_else(|| anyhow::anyhow!("working tree not found"))?
        .to_path_buf();

    let renames = Rewrites {
        copies: None,
        percentage: Some(0.5),
        limit: 1000,
        ..Default::default()
    };
    let changes = repo
        .status(gix::progress::Discard)?
        // Here we discard the `status.showUntrackedFiles` config, as it makes little sense in
        // our case to not list new (untracked) files. We could have respected this config
        // if the default value weren't `Collapsed` though, as this default value would render
        // the feature unusable to many.
        .untracked_files(UntrackedFiles::Files)
        // Turn on file rename detection, which is off by default.
        .index_worktree_rewrites(Some(renames))
        .tree_index_track_renames(TrackRenames::Given(renames))
        // No filtering based on path
        .into_iter(None)?;

    for item in changes {
        let Ok(item) = item.map_err(|err| f(Err(err.into()))) else {
            continue;
        };
        let change = match item {
            Item::IndexWorktree(item) => unstaged(&work_dir, item)?,
            Item::TreeIndex(change) => staged(repo, &work_dir, change)?,
        };
        if let Some(change) = change
            && !f(Ok(change))
        {
            break;
        }
    }

    Ok(())
}

/// A change between what is staged and the files on disk.
fn unstaged(work_dir: &Path, item: index_worktree::Item) -> Result<Option<FileChange>> {
    use index_worktree::Item;
    let (path, kind) = match item {
        Item::Modification {
            rela_path, status, ..
        } => {
            let kind = match status {
                EntryStatus::Conflict { .. } => ChangeKind::Conflict,
                EntryStatus::Change(Change::Removed) => ChangeKind::Deleted,
                EntryStatus::Change(Change::Modification { .. }) => ChangeKind::Modified,
                // Files marked with `git add --intent-to-add`. Such files
                // still show up as new in `git status`, so it's appropriate
                // to show them the same way as untracked files in the
                // "changed file" picker. One example of this being used
                // is Jujutsu, a Git-compatible VCS. It marks all new files
                // with `--intent-to-add` automatically.
                EntryStatus::IntentToAdd => ChangeKind::New,
                _ => return Ok(None),
            };
            (rela_path, kind)
        }
        Item::DirectoryContents { entry, .. } if entry.status == Status::Untracked => {
            (entry.rela_path, ChangeKind::New)
        }
        Item::Rewrite {
            source,
            dirwalk_entry,
            ..
        } => {
            let from = work_dir.join(source.rela_path().to_path()?);
            (dirwalk_entry.rela_path, ChangeKind::Renamed { from })
        }
        _ => return Ok(None),
    };
    Ok(Some(FileChange {
        path: work_dir.join(path.to_path()?),
        kind,
        is_staged: false,
    }))
}

/// A change between the last commit and what is staged.
fn staged(repo: &Repository, work_dir: &Path, change: StagedChange) -> Result<Option<FileChange>> {
    let (path, kind) = match change {
        StagedChange::Addition {
            location, index, ..
        } => {
            // Only the name of such a file is staged, so it is shown as not staged above.
            let entries = repo.index_or_empty()?;
            let entry = entries.entries().get(index);
            if entry.is_some_and(|it| it.flags.contains(Flags::INTENT_TO_ADD)) {
                return Ok(None);
            }
            (location, ChangeKind::New)
        }
        StagedChange::Deletion { location, .. } => (location, ChangeKind::Deleted),
        StagedChange::Modification { location, .. } => (location, ChangeKind::Modified),
        StagedChange::Rewrite {
            source_location,
            location,
            ..
        } => {
            let from = work_dir.join(source_location.to_path()?);
            (location, ChangeKind::Renamed { from })
        }
    };
    Ok(Some(FileChange {
        path: work_dir.join(path.to_path()?),
        kind,
        is_staged: true,
    }))
}
