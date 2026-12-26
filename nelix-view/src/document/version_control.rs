//! What git says about the file of a document.

use std::{path::Path, sync::Arc};

use arc_swap::ArcSwap;
use nelix_core::Rope;
use nelix_vcs::{DiffHandle, DiffProviderRegistry};

use super::{Document, from_reader};

/// What git says about a file. Reading it takes a while in a large repository.
pub struct VersionControl {
    /// The text in the last commit. `None` if git doesn't know the file.
    diff_base: Option<Vec<u8>>,
    /// The text that is staged, if it is another one.
    staged: Option<Vec<u8>>,
    head: Option<Arc<ArcSwap<Box<str>>>>,
}

impl VersionControl {
    pub fn read(providers: &DiffProviderRegistry, path: &Path, trust_full: bool) -> Self {
        let diff_base = providers.get_diff_base(path, trust_full);
        let staged = providers
            .get_staged_text(path, trust_full)
            .filter(|text| diff_base.as_ref() != Some(text));
        // Everything in a new file is an addition once it is staged.
        let diff_base = diff_base.or_else(|| staged.is_some().then(Vec::new));
        Self {
            diff_base,
            staged,
            head: providers.get_current_head_name(path, trust_full),
        }
    }
}

impl Document {
    /// The differences to the last commit.
    pub fn diff_handle(&self) -> Option<&DiffHandle> {
        self.diff_handle.as_ref()
    }

    /// The differences to what is staged. `None` if that is the same as the last commit.
    pub fn unstaged_diff(&self) -> Option<&DiffHandle> {
        self.unstaged_diff.as_ref()
    }

    /// The differences that the user sees: to the other side while this document is compared with
    /// something, and to the last commit otherwise. For the old text, they are inverted.
    pub fn shown_diff(&self) -> Option<&DiffHandle> {
        self.compared.as_ref().or(self.diff_handle.as_ref())
    }

    pub(crate) fn set_compared_diff(&mut self, diff: Option<DiffHandle>) {
        self.compared = diff;
    }

    /// The name of the branch, or of the commit if there is no branch.
    pub fn version_control_head(&self) -> Option<Arc<Box<str>>> {
        self.version_control_head.as_ref().map(|a| a.load_full())
    }

    pub fn set_version_control(&mut self, version_control: VersionControl) {
        let VersionControl {
            diff_base,
            staged,
            head,
        } = version_control;
        let decode = |text: Option<Vec<u8>>| {
            let text = from_reader(&mut text?.as_slice(), Some(self.encoding)).ok()?;
            Some(text.0)
        };
        let (diff_base, staged) = (decode(diff_base), decode(staged));
        update(&mut self.diff_handle, diff_base, &self.text);
        update(&mut self.unstaged_diff, staged, &self.text);
        self.version_control_head = head;
        self.look_for_conflicts();
    }

    /// Starts to compare the changed text in parallel.
    pub(super) fn update_diffs(&self) {
        for diff in [&self.diff_handle, &self.unstaged_diff, &self.compared] {
            if let Some(diff) = diff {
                diff.update_document(self.text.clone(), false);
            }
        }
    }
}

fn update(diff: &mut Option<DiffHandle>, base: Option<Rope>, text: &Rope) {
    match (&diff, base) {
        (Some(diff), Some(base)) => {
            if *diff.load().diff_base() != base {
                diff.update_diff_base(base);
            }
        }
        (None, Some(base)) => *diff = Some(DiffHandle::new(base, text.clone())),
        (_, None) => *diff = None,
    }
}
