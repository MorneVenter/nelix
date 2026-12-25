//! Reads what is in folders. This can take long, so only do it on a background thread.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

use ignore::WalkBuilder;

/// The most items to look through with a filter.
const MAX_INDEXED: usize = 500_000;

/// What is in each of a number of folders.
pub type Contents = HashMap<PathBuf, Vec<Entry>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: OsString,
    /// Also true for a link to a folder.
    pub is_folder: bool,
    pub is_link: bool,
    /// Whether git ignores it.
    pub is_ignored: bool,
}

impl Entry {
    /// Whether it is out of sight on request, because of its name or because git ignores it.
    pub fn is_hidden(&self) -> bool {
        self.is_ignored || self.name.as_encoded_bytes().starts_with(b".")
    }

    /// Folders first, and then by name without regard to case.
    fn order(&self, other: &Self) -> Ordering {
        let key = |entry: &Self| {
            let name = entry.name.to_string_lossy().to_lowercase();
            (!entry.is_folder, name)
        };
        key(self)
            .cmp(&key(other))
            .then_with(|| self.name.cmp(&other.name))
    }
}

fn sort(entries: &mut [Entry]) {
    entries.sort_by(Entry::order);
}

/// Walks like git does, but also finds hidden files.
fn walk(folder: &Path) -> WalkBuilder {
    let mut walk = WalkBuilder::new(folder);
    // `.ignore` files are for searching, and say nothing about git.
    walk.hidden(false).ignore(false);
    walk
}

/// What is in `folder`. If the folder itself is ignored, that doesn't show in its entries.
pub fn read_folder(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        // Something can disappear at any time.
        let Ok(entry) = entry else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_link = file_type.is_symlink();
        entries.push(Entry {
            name: entry.file_name(),
            is_folder: file_type.is_dir() || is_link && entry.path().is_dir(),
            is_link,
            is_ignored: false,
        });
    }
    let known: HashSet<OsString> = walk(folder)
        .max_depth(Some(1))
        .build()
        .filter_map(|entry| Some(entry.ok()?.file_name().to_owned()))
        .collect();
    for entry in &mut entries {
        entry.is_ignored = !known.contains(&entry.name);
    }
    sort(&mut entries);
    Ok(entries)
}

/// Everything below `root`, except what git ignores and git's own files.
pub fn read_all(root: &Path, include_hidden: bool) -> Contents {
    let mut contents = Contents::new();
    let entries = walk(root)
        .hidden(!include_hidden)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for entry in entries.flatten().take(MAX_INDEXED) {
        // The first one is the root itself.
        let (Some(file_type), 1..) = (entry.file_type(), entry.depth()) else {
            continue;
        };
        let Some(folder) = entry.path().parent() else {
            continue;
        };
        let is_link = file_type.is_symlink();
        let item = Entry {
            name: entry.file_name().to_owned(),
            is_folder: file_type.is_dir() || is_link && entry.path().is_dir(),
            is_link,
            is_ignored: false,
        };
        match contents.get_mut(folder) {
            Some(entries) => entries.push(item),
            None => {
                contents.insert(folder.to_owned(), vec![item]);
            }
        }
    }
    contents.values_mut().for_each(|entries| sort(entries));
    contents
}

#[cfg(test)]
mod test {
    use super::*;

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for folder in [".git", "b/inner", "target"] {
            fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        for file in ["a", "C", ".env", "b/inner/file", "b/x.log", "target/out"] {
            fs::write(dir.path().join(file), "").unwrap();
        }
        fs::write(dir.path().join(".gitignore"), "target/\n*.log\n").unwrap();
        dir
    }

    fn names(entries: &[Entry], filter: impl Fn(&Entry) -> bool) -> Vec<&str> {
        let entries = entries.iter().filter(|entry| filter(entry));
        entries.map(|entry| entry.name.to_str().unwrap()).collect()
    }

    #[test]
    fn folders_come_first_and_case_does_not_matter() {
        let dir = project();
        let entries = read_folder(dir.path()).unwrap();
        assert_eq!(
            names(&entries, |_| true),
            [".git", "b", "target", ".env", ".gitignore", "a", "C"]
        );
        assert_eq!(names(&entries, |it| it.is_folder), [".git", "b", "target"]);
    }

    #[test]
    fn finds_out_what_git_ignores() {
        let dir = project();
        let entries = read_folder(dir.path()).unwrap();
        assert_eq!(names(&entries, |it| it.is_ignored), ["target"]);
        // Because of a file further up.
        let entries = read_folder(&dir.path().join("b")).unwrap();
        assert_eq!(names(&entries, |it| it.is_ignored), ["x.log"]);
        assert!(read_folder(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn reads_everything_that_git_does_not_ignore() {
        let dir = project();
        let all = read_all(dir.path(), true);
        assert_eq!(
            names(&all[dir.path()], |_| true),
            ["b", ".env", ".gitignore", "a", "C"]
        );
        assert_eq!(names(&all[&dir.path().join("b")], |_| true), ["inner"]);
        assert_eq!(names(&all[&dir.path().join("b/inner")], |_| true), ["file"]);
        let visible = read_all(dir.path(), false);
        assert_eq!(names(&visible[dir.path()], |_| true), ["b", "a", "C"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_is_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("folder")).unwrap();
        std::os::unix::fs::symlink("folder", dir.path().join("link")).unwrap();
        std::os::unix::fs::symlink("missing", dir.path().join("broken")).unwrap();
        let entries = read_folder(dir.path()).unwrap();
        assert_eq!(names(&entries, |it| it.is_folder), ["folder", "link"]);
        assert_eq!(names(&entries, |it| it.is_link), ["link", "broken"]);
    }
}
