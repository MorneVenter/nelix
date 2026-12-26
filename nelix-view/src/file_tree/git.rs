//! Which files differ from what git last recorded.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::channel,
};

use nelix_vcs::{ChangeKind, DiffProviderRegistry, FileChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    /// Whether all of it is staged.
    pub is_staged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    New,
    Modified,
    Renamed,
    /// Only for the folders that a deleted file was in.
    Deleted,
    Conflict,
}

impl Change {
    /// What to show for a folder that contains both.
    fn and(self, other: Self) -> Self {
        let kind = match (self.kind, other.kind) {
            (Kind::Conflict, _) | (_, Kind::Conflict) => Kind::Conflict,
            (kind, other) if kind == other => kind,
            _ => Kind::Modified,
        };
        let is_staged = self.is_staged && other.is_staged;
        Self { kind, is_staged }
    }

    /// What to show for a file where `other` was done after this was staged, or before that.
    fn with(self, other: Self) -> Self {
        let (staged, later) = match self.is_staged {
            true => (self.kind, other.kind),
            false => (other.kind, self.kind),
        };
        let kind = match (staged, later) {
            (_, Kind::Conflict | Kind::Deleted) => later,
            // Taken out of git, but still there.
            (Kind::Deleted, _) => later,
            _ => staged,
        };
        let is_staged = false;
        Self { kind, is_staged }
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
    let mut files = Changes::new();
    for file in found {
        let kind = match file.kind {
            ChangeKind::New => Kind::New,
            ChangeKind::Modified => Kind::Modified,
            ChangeKind::Conflict => Kind::Conflict,
            ChangeKind::Deleted => Kind::Deleted,
            ChangeKind::Renamed { .. } => Kind::Renamed,
        };
        let is_staged = file.is_staged;
        let path = nelix_stdx::path::normalize(&file.path);
        let inside = path.strip_prefix(root).ok().or_else(|| {
            let real_root = real_root.as_ref().ok()?;
            path.strip_prefix(real_root).ok()
        });
        let Some(inside) = inside else {
            continue;
        };
        let change = Change { kind, is_staged };
        files
            .entry(root.join(inside))
            .and_modify(|it: &mut Change| *it = it.with(change))
            .or_insert(change);
    }
    let mut changes = Changes::new();
    for (path, change) in files {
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
        let file = |name: &str, kind: ChangeKind, is_staged: bool| FileChange {
            path: path(name),
            kind,
            is_staged,
        };
        let changes = collect(
            dir.path(),
            [
                file("new/a", ChangeKind::New, false),
                file("new/b/c", ChangeKind::New, false),
                file("mixed/a", ChangeKind::Modified, false),
                file("mixed/b", ChangeKind::Deleted, true),
                file("both/x/a", ChangeKind::Conflict, false),
                file("both/b", ChangeKind::Modified, false),
                file("staged/a", ChangeKind::New, true),
                file("staged/b", ChangeKind::New, true),
                file("part/a", ChangeKind::Modified, false),
                file("part/a", ChangeKind::New, true),
                FileChange {
                    path: PathBuf::from("elsewhere"),
                    ..file("", ChangeKind::Modified, false)
                },
            ],
        );
        for (name, kind, is_staged) in [
            ("new", Kind::New, false),
            ("new/b", Kind::New, false),
            ("mixed", Kind::Modified, false),
            ("mixed/b", Kind::Deleted, true),
            ("both", Kind::Conflict, false),
            ("both/b", Kind::Modified, false),
            ("staged", Kind::New, true),
            ("part/a", Kind::New, false),
            ("part", Kind::New, false),
        ] {
            assert_eq!(changes[&path(name)], Change { kind, is_staged }, "{name}");
        }
        assert_eq!(changes.len(), 16);
    }
}
