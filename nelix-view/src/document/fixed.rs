//! Documents that show an old text, which can't be edited.

use nelix_core::{Rope, diff::compare_ropes};

use super::Document;
use crate::View;

pub(super) struct FixedText {
    text: Rope,
    title: String,
}

impl Document {
    /// A document for an old text of the same file, which can't be edited. `title` says what it
    /// is, in place of a path.
    pub(crate) fn other_version(&self, text: Rope, title: String) -> Self {
        let encoding = Some((self.encoding, self.has_bom));
        let mut doc = Self::from(text, encoding, self.config.clone(), self.syn_loader.clone());
        let text = doc.text.clone();
        doc.fixed = Some(FixedText { text, title });
        doc.readonly = true;
        doc.indent_style = self.indent_style;
        doc.set_language(self.language.clone());
        doc
    }

    /// What the text is, if it isn't that of a file.
    pub fn title(&self) -> Option<&str> {
        Some(&self.fixed.as_ref()?.title)
    }

    /// Whether the text can't be edited.
    pub fn is_fixed(&self) -> bool {
        self.fixed.is_some()
    }

    /// Takes back edits of a text that can't be edited. Returns whether there were any.
    pub(crate) fn restore_fixed_text(&mut self, view: &mut View) -> bool {
        let Some(FixedText { text, .. }) = &self.fixed else {
            return false;
        };
        if self.text.is_instance(text) || self.text == *text {
            return false;
        }
        let change = compare_ropes(&self.text, text);
        self.apply(&change, view.id);
        self.append_changes_to_history(view);
        self.reset_modified();
        // Comparing this again is quick.
        if let Some(fixed) = &mut self.fixed {
            fixed.text = self.text.clone();
        }
        true
    }
}
