//! The files that were opened lately, remembered for each workspace after a restart.
//!
//! Each workspace has a file at `state_dir()/recent_files/<sha256(workspace_path)>`. Its first line
//! is the path of the workspace, and the others are the files, with the latest one first. Only
//! paths are stored. Editors that run at the same time share these files, so an editor locks one
//! and adds to what is in it, instead of writing what it remembers itself.

use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use parking_lot::Mutex;

use crate::workspace_trust::path_filename;

const MAX_FILES: usize = 100;

#[derive(Clone, Debug)]
pub struct RecentFiles {
    folder: PathBuf,
    /// The workspaces and files that aren't saved yet, with the latest one last.
    unsaved: Arc<Mutex<Vec<(PathBuf, PathBuf)>>>,
}

impl RecentFiles {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            unsaved: Arc::default(),
        }
    }

    /// Puts a file at the top of the list of a workspace. It has to be saved with [`Self::save`].
    pub fn add(&self, workspace: &Path, file: &Path) {
        // Files of git are messages that are only written once.
        let is_in_git = file.iter().any(|name| name == ".git");
        let is_one_line = |path: &Path| path.to_str().is_some_and(|it| !it.contains(['\n', '\r']));
        if !is_in_git && is_one_line(workspace) && is_one_line(file) {
            let mut unsaved = self.unsaved.lock();
            unsaved.push((workspace.to_owned(), file.to_owned()));
        }
    }

    /// Saves what was added. Waits for other editors, so don't call this where keys are handled.
    pub fn save(&self) -> io::Result<()> {
        loop {
            let workspace = self.unsaved.lock().last().map(|(it, _)| it.clone());
            let Some(workspace) = workspace else {
                return Ok(());
            };
            self.update(&workspace)?;
        }
    }

    /// The files of a workspace, with the latest one first. Waits like [`Self::save`].
    pub fn list(&self, workspace: &Path) -> io::Result<Vec<PathBuf>> {
        self.update(workspace)
    }

    /// Adds the unsaved files of a workspace to the saved ones, and returns all of them.
    fn update(&self, workspace: &Path) -> io::Result<Vec<PathBuf>> {
        std::fs::create_dir_all(&self.folder)?;
        let mut storage = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folder.join(path_filename(workspace)))?;
        // Closing the file unlocks it.
        storage.lock()?;
        let mut content = Vec::new();
        storage.read_to_end(&mut content)?;
        let content = String::from_utf8_lossy(&content);
        let saved = content.lines().skip(1).map(PathBuf::from).collect();

        // Taken only now, so that they are saved in the order they were added in.
        let mut added = Vec::new();
        self.unsaved.lock().retain(|(of, file)| {
            let is_kept = of != workspace;
            if !is_kept {
                added.push(file.clone());
            }
            is_kept
        });
        if added.is_empty() {
            return Ok(saved);
        }

        let files = merge(added, saved);
        let mut content = format!("{}\n", workspace.display());
        for file in &files {
            content.push_str(&format!("{}\n", file.display()));
        }
        storage.rewind()?;
        storage.write_all(content.as_bytes())?;
        storage.set_len(content.len() as u64)?;
        Ok(files)
    }
}

/// Puts files that were added, the latest one last, in front of the saved ones.
fn merge(added: Vec<PathBuf>, saved: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for file in added.into_iter().rev().chain(saved) {
        if files.len() < MAX_FILES && !files.contains(&file) {
            files.push(file);
        }
    }
    files
}

#[cfg(test)]
mod test {
    use super::*;

    fn paths<const N: usize>(names: [&str; N]) -> Vec<PathBuf> {
        names.map(PathBuf::from).to_vec()
    }

    #[test]
    fn editors_share_the_list_of_a_workspace() {
        let folder = tempfile::tempdir().unwrap();
        let one = RecentFiles::new(folder.path().join("recent"));
        let other = RecentFiles::new(folder.path().join("recent"));
        let workspace = Path::new("project");
        one.add(workspace, Path::new("a"));
        one.add(workspace, Path::new("b"));
        one.save().unwrap();
        other.add(workspace, Path::new("c"));
        other.add(Path::new("elsewhere"), Path::new("d"));
        other.add(workspace, Path::new("a"));
        other.save().unwrap();
        one.add(workspace, Path::new("e"));

        assert_eq!(one.list(workspace).unwrap(), paths(["e", "a", "c", "b"]));
        assert_eq!(other.list(workspace).unwrap(), paths(["e", "a", "c", "b"]));
        assert_eq!(one.list(Path::new("elsewhere")).unwrap(), paths(["d"]));
    }

    #[test]
    fn the_list_is_limited() {
        let saved = (0..MAX_FILES).map(|n| n.to_string().into()).collect();
        let files = merge(paths(["new"]), saved);
        assert_eq!(files.len(), MAX_FILES);
        assert_eq!(files[..2], paths(["new", "0"]));
    }

    #[test]
    fn messages_of_git_are_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let recent = RecentFiles::new(folder.path().to_owned());
        let workspace = Path::new("project");
        for file in [
            "project/.git/COMMIT_EDITMSG",
            "project/.git/worktrees/other/MERGE_MSG",
            "project/.gitignore",
            "two\nlines",
        ] {
            recent.add(workspace, Path::new(file));
        }
        let expected = paths(["project/.gitignore"]);
        assert_eq!(recent.list(workspace).unwrap(), expected);
    }
}
