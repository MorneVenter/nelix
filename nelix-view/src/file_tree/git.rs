//! Which files differ from what git last recorded.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::channel,
};

use nelix_vcs::{DiffProviderRegistry, FileChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Untracked,
    Modified,
    Renamed,
    /// Only for the folders that a deleted file was in.
    Deleted,
    Conflict,
}

impl Change {
    /// What to show for a folder that contains both.
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Conflict, _) | (_, Self::Conflict) => Self::Conflict,
            _ if self == other => self,
            _ => Self::Modified,
        }
    }
}

/// The changed files below a folder, and the folders that contain them.
pub type Changes = HashMap<PathBuf, Change>;

/// Finds the changes below `root`. Call this from a runtime, but on a thread where it may block.
pub fn find_changes(providers: DiffProviderRegistry, root: &Path, trust_full: bool) -> Changes {
    let (sender, found) = channel();
    providers.for_each_changed_file(root.to_owned(), trust_full, move |change| {
        match change {
            Ok(change) => sender.send(change).is_ok(),
            Err(err) => {
                // Such as when this isn't a repository.
                log::debug!("no changes for the file tree: {err:#}");
                true
            }
        }
    });
    collect(root, found)
}

fn collect(root: &Path, found: impl IntoIterator<Item = FileChange>) -> Changes {
    // Git tells where the files really are.
    let real_root = std::fs::canonicalize(root).map(nelix_stdx::path::normalize);
    let mut changes = Changes::new();
    for file in found {
        let change = match file {
            FileChange::Untracked { .. } => Change::Untracked,
            FileChange::Modified { .. } => Change::Modified,
            FileChange::Conflict { .. } => Change::Conflict,
            FileChange::Deleted { .. } => Change::Deleted,
            FileChange::Renamed { .. } => Change::Renamed,
        };
        let path = nelix_stdx::path::normalize(file.path());
        let inside = path.strip_prefix(root).ok().or_else(|| {
            let real_root = real_root.as_ref().ok()?;
            path.strip_prefix(real_root).ok()
        });
        let Some(inside) = inside else {
            continue;
        };
        let path = root.join(inside);
        for around in path.ancestors().take_while(|it| *it != root) {
            changes
                .entry(around.to_owned())
                .and_modify(|it| *it = it.and(change))
                .or_insert(change);
        }
    }
    changes
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn folders_sum_up_what_is_in_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let changes = collect(
            dir.path(),
            [
                FileChange::Untracked {
                    path: path("new/a"),
                },
                FileChange::Untracked {
                    path: path("new/b/c"),
                },
                FileChange::Modified {
                    path: path("mixed/a"),
                },
                FileChange::Deleted {
                    path: path("mixed/b"),
                },
                FileChange::Conflict {
                    path: path("both/x/a"),
                },
                FileChange::Modified {
                    path: path("both/b"),
                },
                FileChange::Modified {
                    path: PathBuf::from("elsewhere"),
                },
            ],
        );
        assert_eq!(changes[&path("new")], Change::Untracked);
        assert_eq!(changes[&path("new/b")], Change::Untracked);
        assert_eq!(changes[&path("mixed")], Change::Modified);
        assert_eq!(changes[&path("mixed/b")], Change::Deleted);
        assert_eq!(changes[&path("both")], Change::Conflict);
        assert_eq!(changes[&path("both/b")], Change::Modified);
        assert_eq!(changes.len(), 11);
    }
}
