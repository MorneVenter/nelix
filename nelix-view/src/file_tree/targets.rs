//! Works out which items an operation is about and where they go.

use std::{
    collections::{BTreeSet, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Leaves out paths inside others.
pub fn outermost(paths: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let is_inside = |path: &Path| path.ancestors().skip(1).any(|it| paths.contains(it));
    let paths = paths.iter().filter(|path| !is_inside(path));
    paths.cloned().collect()
}

/// Something to copy or move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Whether there is something else at `to` already.
    pub is_taken: bool,
}

/// Where `sources` go when they are put into `folder`. A copy beside its original gets a name of
/// its own, and moving something to where it is already is left out.
pub fn transfers(
    sources: &[PathBuf],
    folder: &Path,
    copy: bool,
    exists: impl Fn(&Path) -> bool,
) -> Vec<Transfer> {
    let mut used = HashSet::new();
    let mut transfers = Vec::new();
    for from in sources {
        let Some(name) = from.file_name() else {
            continue;
        };
        let mut to = folder.join(name);
        let mut is_taken = false;
        if to == *from {
            if !copy {
                continue;
            }
            to = free_path(&to, |path| exists(path) || used.contains(path));
        } else {
            is_taken = exists(&to);
        }
        used.insert(to.clone());
        transfers.push(Transfer {
            from: from.clone(),
            to,
            is_taken,
        });
    }
    transfers
}

/// A path beside `path` where nothing exists, such as `file copy.txt` for `file.txt`.
fn free_path(path: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default();
    let candidates = (1..).map(|number: usize| {
        let mut name = OsString::from(stem);
        name.push(" copy");
        if number > 1 {
            name.push(format!(" {number}"));
        }
        if let Some(extension) = path.extension() {
            name.push(".");
            name.push(extension);
        }
        path.with_file_name(name)
    });
    candidates
        .into_iter()
        .find(|path| !exists(path))
        .expect("there is no end to the candidates")
}

#[cfg(test)]
mod test {
    use super::*;

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn leaves_out_what_is_inside_another() {
        let all = paths(&["a", "a-b", "a/b", "a/b/c", "d/e"])
            .into_iter()
            .collect();
        assert_eq!(outermost(&all), paths(&["a", "a-b", "d/e"]));
    }

    #[test]
    fn tells_what_would_be_replaced() {
        let exists = |path: &Path| path == Path::new("to/b");
        let found = transfers(&paths(&["a", "b"]), Path::new("to"), false, exists);
        let summary: Vec<_> = found
            .iter()
            .map(|it| (it.to.to_str().unwrap().replace('\\', "/"), it.is_taken))
            .collect();
        assert_eq!(summary, [("to/a".into(), false), ("to/b".into(), true)]);
    }

    #[test]
    fn a_copy_beside_the_original_gets_another_name() {
        let taken = paths(&["f/a.txt", "f/a copy.txt", "f/b"]);
        let exists = |path: &Path| taken.contains(&path.to_owned());
        let sources = paths(&["f/a.txt", "f/b"]);
        let found = transfers(&sources, Path::new("f"), true, exists);
        let to: Vec<_> = found.into_iter().map(|it| it.to).collect();
        assert_eq!(to, paths(&["f/a copy 2.txt", "f/b copy"]));
        // There is nothing to move.
        assert!(transfers(&sources, Path::new("f"), false, exists).is_empty());
    }
}
