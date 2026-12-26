//! `nelix_vcs` provides types for working with diffs from a Version Control System (VCS).
//! Currently `git` is the only supported provider for diffs, but this architecture allows
//! for other providers to be added in the future.

use anyhow::{Result, bail};
use arc_swap::ArcSwap;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

#[cfg(feature = "git")]
mod git;

mod diff;

pub use diff::{DiffHandle, Hunk, partial, words::changed_words};

mod commits;
mod staging;
mod status;

pub use commits::{Commit, CommitDiff, FileVersion};
pub use staging::{IndexChange, Versions};
pub use status::{ChangeKind, FileChange};

const NOT_COMPILED_IN: &str = "This build of the editor has no support for git";

/// Contains all active diff providers. Diff providers are compiled in via features. Currently
/// only `git` is supported.
#[derive(Clone)]
pub struct DiffProviderRegistry {
    providers: Vec<DiffProvider>,
}

// Without git, there is nothing to give the arguments to.
#[cfg_attr(not(feature = "git"), allow(unused_variables))]
impl DiffProviderRegistry {
    /// Get the given file from the VCS. This provides the unedited document as a "base"
    /// for a diff to be created.
    pub fn get_diff_base(&self, file: &Path, trust_full: bool) -> Option<Vec<u8>> {
        self.providers
            .iter()
            .find_map(|provider| match provider.get_diff_base(file, trust_full) {
                Ok(res) => Some(res),
                Err(err) => {
                    log::debug!("{err:#?}");
                    log::debug!("failed to open diff base for {}", file.display());
                    None
                }
            })
    }

    /// The text of a file that is staged, or the committed one if nothing is staged. `None` if git
    /// doesn't know the file, or if it has conflicts.
    pub fn get_staged_text(&self, file: &Path, trust_full: bool) -> Option<Vec<u8>> {
        let text = self
            .providers
            .iter()
            .find_map(|provider| provider.get_staged_text(file, trust_full).ok());
        text.flatten()
    }

    fn first(&self) -> DiffProvider {
        self.providers
            .first()
            .copied()
            .unwrap_or(DiffProvider::None)
    }

    /// Finds the commit that a line comes from. The line counts from 0 in the text that
    /// [`Self::get_diff_base`] returns. This can take long, and ends early when it is canceled.
    pub fn blame(
        &self,
        file: &Path,
        trust_full: bool,
        line: u32,
        is_canceled: &AtomicBool,
    ) -> Result<FileVersion> {
        match self.first() {
            #[cfg(feature = "git")]
            DiffProvider::Git => git::blame(file, trust_full, line, is_canceled),
            DiffProvider::None => bail!(NOT_COMPILED_IN),
        }
    }

    /// Finds the commits that changed a file, with the latest one first, and follows renames.
    /// Passes each to `found` until that returns `false`. This can take long.
    pub fn history(
        &self,
        file: &Path,
        trust_full: bool,
        found: impl FnMut(FileVersion) -> bool,
    ) -> Result<()> {
        match self.first() {
            #[cfg(feature = "git")]
            DiffProvider::Git => git::history(file, trust_full, found),
            DiffProvider::None => bail!(NOT_COMPILED_IN),
        }
    }

    /// Reads the text that `file` had in a commit.
    pub fn text_in_commit(
        &self,
        file: &Path,
        trust_full: bool,
        version: &FileVersion,
    ) -> Result<Vec<u8>> {
        match self.first() {
            #[cfg(feature = "git")]
            DiffProvider::Git => git::text_in_commit(file, trust_full, version),
            DiffProvider::None => bail!(NOT_COMPILED_IN),
        }
    }

    /// Finds out what a commit did to `file`.
    pub fn commit_diff(
        &self,
        file: &Path,
        trust_full: bool,
        version: &FileVersion,
    ) -> Result<CommitDiff> {
        match self.first() {
            #[cfg(feature = "git")]
            DiffProvider::Git => git::commit_diff(file, trust_full, version),
            DiffProvider::None => bail!(NOT_COMPILED_IN),
        }
    }

    /// Changes what is staged for a file in a trusted workspace. `change` gets the versions of
    /// the file and decides what to do. This takes a while, so don't call it where keys are
    /// handled.
    pub fn change_index(
        &self,
        file: &Path,
        change: impl FnOnce(Versions) -> Result<Option<IndexChange>>,
    ) -> Result<()> {
        match self.first() {
            #[cfg(feature = "git")]
            DiffProvider::Git => git::change_index(file, change),
            DiffProvider::None => bail!(NOT_COMPILED_IN),
        }
    }

    /// Get the current name of the current [HEAD](https://stackoverflow.com/questions/2304087/what-is-head-in-git).
    pub fn get_current_head_name(
        &self,
        file: &Path,
        trust_full: bool,
    ) -> Option<Arc<ArcSwap<Box<str>>>> {
        self.providers.iter().find_map(|provider| {
            match provider.get_current_head_name(file, trust_full) {
                Ok(res) => Some(res),
                Err(err) => {
                    log::debug!("{err:#?}");
                    log::debug!("failed to obtain current head name for {}", file.display());
                    None
                }
            }
        })
    }

    /// The files that tell which commit and branch is checked out. When one of them changes, so
    /// may the results of [`Self::get_diff_base`] and [`Self::get_current_head_name`]. Some may
    /// not exist.
    pub fn get_head_files(&self, file: &Path, trust_full: bool) -> Vec<PathBuf> {
        self.providers
            .iter()
            .find_map(|provider| provider.get_head_files(file, trust_full).ok())
            .unwrap_or_default()
    }

    /// Fire-and-forget changed file iteration. Runs everything in a background task. Keeps
    /// iteration until `on_change` returns `false`.
    pub fn for_each_changed_file(
        self,
        cwd: PathBuf,
        trust_full: bool,
        f: impl Fn(Result<FileChange>) -> bool + Send + 'static,
    ) {
        tokio::task::spawn_blocking(move || {
            let mut error = None;
            for provider in &self.providers {
                match provider.for_each_changed_file(&cwd, trust_full, &f) {
                    Ok(()) => return,
                    // The first provider is the one that explains the failure.
                    Err(err) => error = error.or(Some(err)),
                }
            }
            if let Some(err) = error {
                f(Err(err));
            }
        });
    }
}

impl Default for DiffProviderRegistry {
    fn default() -> Self {
        // currently only git is supported
        let providers = vec![
            #[cfg(feature = "git")]
            DiffProvider::Git,
            DiffProvider::None,
        ];
        DiffProviderRegistry { providers }
    }
}

/// A union type that includes all types that implement [DiffProvider]. We need this type to allow
/// cloning [DiffProviderRegistry] as `Clone` cannot be used in trait objects.
///
/// `Copy` is simply to ensure the `clone()` call is the simplest it can be.
#[derive(Copy, Clone)]
enum DiffProvider {
    #[cfg(feature = "git")]
    Git,
    None,
}

// Without git, there is nothing to give the arguments to.
#[cfg_attr(not(feature = "git"), allow(unused_variables))]
impl DiffProvider {
    fn get_diff_base(&self, file: &Path, trust_full: bool) -> Result<Vec<u8>> {
        match self {
            #[cfg(feature = "git")]
            Self::Git => git::get_diff_base(file, trust_full),
            Self::None => bail!(NOT_COMPILED_IN),
        }
    }

    fn get_staged_text(&self, file: &Path, trust_full: bool) -> Result<Option<Vec<u8>>> {
        match self {
            #[cfg(feature = "git")]
            Self::Git => git::get_staged_text(file, trust_full),
            Self::None => bail!(NOT_COMPILED_IN),
        }
    }

    fn get_current_head_name(
        &self,
        file: &Path,
        trust_full: bool,
    ) -> Result<Arc<ArcSwap<Box<str>>>> {
        match self {
            #[cfg(feature = "git")]
            Self::Git => git::get_current_head_name(file, trust_full),
            Self::None => bail!(NOT_COMPILED_IN),
        }
    }

    fn get_head_files(&self, file: &Path, trust_full: bool) -> Result<Vec<PathBuf>> {
        match self {
            #[cfg(feature = "git")]
            Self::Git => git::get_head_files(file, trust_full),
            Self::None => bail!(NOT_COMPILED_IN),
        }
    }

    fn for_each_changed_file(
        &self,
        cwd: &Path,
        trust_full: bool,
        f: impl Fn(Result<FileChange>) -> bool,
    ) -> Result<()> {
        match self {
            #[cfg(feature = "git")]
            Self::Git => git::for_each_changed_file(cwd, trust_full, f),
            Self::None => bail!(NOT_COMPILED_IN),
        }
    }
}
