//! Stages changes as they are in the editor, without saving them.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use nelix_core::{Rope, encoding::Encoding, tidy};
use nelix_vcs::{
    DiffProviderRegistry, IndexChange, Versions,
    partial::{drop_changes, take_changes},
};

use super::{DiskStatus, Document, from_reader, to_writer};
use crate::ViewId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagingAction {
    /// Stages the changes on the selected lines.
    StageChanges,
    StageFile,
    /// Unstages the changes on the selected lines.
    UnstageChanges,
    UnstageFile,
}

/// Something to do with what is staged for a document. It keeps the text as it was when the user
/// asked for it.
pub struct Staging {
    action: StagingAction,
    path: PathBuf,
    name: String,
    text: Rope,
    /// The first and the last line of each selection.
    lines: Vec<(usize, usize)>,
    encoding: &'static Encoding,
    has_bom: bool,
    is_deleted: bool,
}

const TOO_LARGE: &str = "The file is too large to stage a part of it";

impl Document {
    pub fn staging(&self, view: ViewId, action: StagingAction) -> Result<Staging> {
        let path = self.path().context("This buffer has no file yet")?;
        if self.lossy_decode {
            // The same reason why it can't be saved.
            bail!("Some of the file isn't valid {}", self.encoding.name());
        }
        // A file that git lists as deleted opens as an empty buffer.
        let is_empty = self.text.chars().all(|ch| matches!(ch, '\r' | '\n'));
        let is_deleted = !path.exists() && (is_empty || self.disk_status() == DiskStatus::Deleted);
        Ok(Staging {
            action,
            path: path.to_owned(),
            name: self.display_name().into_owned(),
            text: self.text_to_save(),
            lines: self
                .selection(view)
                .line_ranges(self.text.slice(..))
                .collect(),
            encoding: self.encoding,
            has_bom: self.has_bom,
            is_deleted,
        })
    }

    /// The text that saving would write, apart from what a formatter would do.
    fn text_to_save(&self) -> Rope {
        let mut text = self.text.clone();
        if self.trim_trailing_whitespace() {
            tidy::trim_trailing_whitespace(&text).apply(&mut text);
        }
        if self.config.load().trim_final_newlines
            && let Some(change) = tidy::trim_final_newlines(&text)
        {
            change.apply(&mut text);
        }
        if self.insert_final_newline()
            && let Some(change) = tidy::insert_final_newline(&text, self.line_ending)
        {
            change.apply(&mut text);
        }
        text
    }
}

impl Staging {
    /// Does it, and returns what to tell the user. This takes a while, so it can't be done where
    /// keys are handled.
    pub fn run(self, providers: &DiffProviderRegistry) -> Result<String> {
        let mut message = String::new();
        providers.change_index(&self.path, |versions| {
            let (change, done) = self.decide(versions)?;
            message = done;
            Ok(change)
        })?;
        Ok(message)
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    fn decide(&self, versions: Versions) -> Result<(Option<IndexChange>, String)> {
        let name = &self.name;
        let changes = |count: usize| match count {
            1 => "1 change".to_owned(),
            count => format!("{count} changes"),
        };
        match self.action {
            StagingAction::StageChanges if versions.has_conflict => {
                bail!("Resolve the conflicts first, and then stage the whole file")
            }
            StagingAction::UnstageChanges | StagingAction::UnstageFile if versions.has_conflict => {
                bail!("Nothing is staged, because the file has conflicts")
            }
            StagingAction::StageChanges | StagingAction::StageFile if self.is_deleted => {
                if versions.staged.is_none() && !versions.has_conflict {
                    if versions.committed.is_none() {
                        bail!("There is nothing to stage, because the file doesn't exist yet");
                    }
                    return Ok((None, format!("The deletion of '{name}' is already staged")));
                }
                let done = format!("Staged the deletion of '{name}'");
                Ok((Some(IndexChange::Remove), done))
            }
            StagingAction::StageFile => {
                let text = self.encode(&self.text)?;
                if versions.staged.as_ref() == Some(&text) {
                    return Ok((None, format!("Everything in '{name}' is already staged")));
                }
                let has_markers =
                    versions.has_conflict && !nelix_core::conflicts::find(&self.text).is_empty();
                let done = match has_markers {
                    true => format!("Staged '{name}', but there are still conflicts in it"),
                    false => format!("Staged '{name}'"),
                };
                Ok((Some(IndexChange::Write(text)), done))
            }
            StagingAction::StageChanges => {
                let staged = self.decode(versions.staged)?;
                let (text, count) =
                    take_changes(&staged, &self.text, &self.lines).context(TOO_LARGE)?;
                if count == 0 {
                    bail!("There is no change here that could be staged");
                }
                let text = IndexChange::Write(self.encode(&text)?);
                Ok((Some(text), format!("Staged {}", changes(count))))
            }
            StagingAction::UnstageFile => {
                if versions.staged == versions.committed {
                    return Ok((None, format!("Nothing in '{name}' is staged")));
                }
                Ok((Some(IndexChange::Reset), format!("Unstaged '{name}'")))
            }
            StagingAction::UnstageChanges => {
                let committed = self.decode(versions.committed)?;
                let staged = self.decode(versions.staged)?;
                let (text, count) = drop_changes(&committed, &staged, &self.text, &self.lines)
                    .context(TOO_LARGE)?;
                if count == 0 {
                    bail!("There is no staged change here");
                }
                let change = if text == committed {
                    IndexChange::Reset
                } else {
                    IndexChange::Write(self.encode(&text)?)
                };
                Ok((Some(change), format!("Unstaged {}", changes(count))))
            }
        }
    }

    fn decode(&self, text: Option<Vec<u8>>) -> Result<Rope> {
        let text = text.unwrap_or_default();
        let (text, _, _, is_lossy) = from_reader(&mut text.as_slice(), Some(self.encoding))?;
        if is_lossy {
            let encoding = self.encoding.name();
            bail!("Git has a version of the file that isn't valid {encoding}");
        }
        Ok(text)
    }

    fn encode(&self, text: &Rope) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let encoding = (self.encoding, self.has_bom);
        nelix_lsp::block_on(to_writer(&mut bytes, encoding, text))?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod test {
    use nelix_core::encoding;

    use super::*;

    fn staging(action: StagingAction, text: &str, line: usize) -> Staging {
        Staging {
            action,
            path: "file".into(),
            name: "file".into(),
            text: text.into(),
            lines: vec![(line, line)],
            encoding: encoding::UTF_8,
            has_bom: false,
            is_deleted: false,
        }
    }

    fn versions(committed: &[u8], staged: &[u8]) -> Versions {
        Versions {
            committed: Some(committed.to_vec()),
            staged: Some(staged.to_vec()),
            has_conflict: false,
        }
    }

    #[test]
    fn text_is_staged_in_the_encoding_of_the_file() {
        let mut staging = staging(StagingAction::StageChanges, "é\r\nü\r\n", 1);
        staging.encoding = encoding::WINDOWS_1252;
        let (change, message) = staging
            .decide(versions(b"\xe9\r\na\r\n", b"\xe9\r\na\r\n"))
            .unwrap();
        let expected = IndexChange::Write(b"\xe9\r\n\xfc\r\n".to_vec());
        assert_eq!(change, Some(expected));
        assert_eq!(message, "Staged 1 change");

        staging.encoding = encoding::UTF_16LE;
        staging.has_bom = true;
        staging.action = StagingAction::StageFile;
        let (change, _) = staging.decide(Versions::default()).unwrap();
        let bytes = b"\xff\xfe\xe9\0\r\0\n\0\xfc\0\r\0\n\0".to_vec();
        assert_eq!(change, Some(IndexChange::Write(bytes)));
    }

    #[test]
    fn unstaging_everything_resets_the_file() {
        let staging = staging(StagingAction::UnstageChanges, "a\nB\n", 1);
        let (change, _) = staging.decide(versions(b"a\nb\n", b"a\nB\n")).unwrap();
        assert_eq!(change, Some(IndexChange::Reset));
        let (change, _) = staging.decide(versions(b"a\nb\n", b"A\nB\n")).unwrap();
        // They are next to each other, so they are one change.
        assert_eq!(change, Some(IndexChange::Reset));
        let (change, _) = staging
            .decide(versions(b"a\nb\n", b"a\nB\nc\nd\n"))
            .unwrap();
        assert_eq!(change, Some(IndexChange::Reset));
        assert!(staging.decide(versions(b"a\nB\n", b"a\nB\n")).is_err());
    }

    #[test]
    fn changes_in_a_conflict_are_refused() {
        let mut staging = staging(StagingAction::StageChanges, "a\n", 0);
        let versions = Versions {
            has_conflict: true,
            ..Versions::default()
        };
        assert!(staging.decide(versions.clone()).is_err());
        staging.action = StagingAction::UnstageFile;
        assert!(staging.decide(versions.clone()).is_err());
        staging.action = StagingAction::StageFile;
        assert_eq!(staging.decide(versions).unwrap().1, "Staged 'file'");
    }
}
