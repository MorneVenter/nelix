//! Creating, renaming, copying, moving and deleting files from the tree.
//!
//! Nothing is replaced or permanently deleted without asking. What the user agreed to is passed
//! on as [`Existing::Replace`], and everything else as [`Existing::Keep`], so something that
//! appears in the meantime is safe too.

use std::{
    collections::HashSet,
    fmt::Write as _,
    io,
    path::{MAIN_SEPARATOR, Path, PathBuf},
};

use nelix_view::{
    Editor,
    file_operations::{Existing, FileOperation, has_trash, is_taken, move_target},
    file_tree::{
        FileTree,
        targets::{Transfer, transfers},
    },
    handlers::file_tree::FileTreeEvent,
};

use super::FileTreePanel;
use crate::{
    commands::{
        Context,
        files::{Outcome, run_operations},
    },
    compositor,
    job::{self, Callback, Job},
    ui::{self, EditorView, Prompt, PromptEvent, menu},
};

/// How many names to list in a message.
const MAX_NAMES: usize = 3;

const CONFIRM_ID: &str = "file-tree-confirm";

/// What `p` pastes.
#[derive(Debug, Clone)]
pub(super) struct Clipboard {
    pub paths: Vec<PathBuf>,
    pub is_cut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verb {
    Create,
    Rename,
    Copy,
    Move,
    Trash,
    Delete,
}

impl Verb {
    fn past(self) -> &'static str {
        match self {
            Self::Create => "Created",
            Self::Rename => "Renamed",
            Self::Copy => "Copied",
            Self::Move | Self::Trash => "Moved",
            Self::Delete => "Deleted",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Trash => " to the trash",
            _ => "",
        }
    }
}

/// Operations to run together.
#[derive(Debug, Clone)]
struct Work {
    verb: Verb,
    operations: Vec<FileOperation>,
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().replace(char::is_control, "\u{fffd}")
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Such as `'a'`, `'a' and 'b'` or `'a', 'b', 'c' and 4 more`.
fn list(paths: &[impl AsRef<Path>]) -> String {
    let mut names: Vec<_> = paths
        .iter()
        .take(MAX_NAMES)
        .map(|path| format!("'{}'", name(path.as_ref())))
        .collect();
    if paths.len() > MAX_NAMES {
        names.push(format!("{} more", paths.len() - MAX_NAMES));
    }
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// Such as `'a'` or `3 items`.
fn count(paths: &[impl AsRef<Path>]) -> String {
    match paths {
        [path] => format!("'{}'", name(path.as_ref())),
        _ => format!("{} items", paths.len()),
    }
}

/// Says what succeeded and what didn't.
fn report(verb: Verb, outcome: &Outcome) -> Result<String, String> {
    let done: Vec<_> = outcome.done.iter().map(FileOperation::subject).collect();
    let (past, suffix) = (verb.past(), verb.suffix());
    if outcome.failed.is_empty() {
        return Ok(format!("{past} {}{suffix}", count(&done)));
    }
    let mut message = if done.is_empty() {
        "Failed: ".to_owned()
    } else {
        format!("{past} {}{suffix}, but failed: ", list(&done))
    };
    for (index, (operation, err)) in outcome.failed.iter().enumerate() {
        if index == MAX_NAMES {
            let _ = write!(message, "; {} more", outcome.failed.len() - MAX_NAMES);
            break;
        }
        let separator = if index > 0 { "; " } else { "" };
        let name = name(operation.subject());
        let _ = write!(message, "{separator}'{name}' ({err})");
    }
    Err(message)
}

/// The files with unsaved changes at or below any of `paths`.
fn unsaved(editor: &Editor, paths: &[impl AsRef<Path>]) -> Vec<PathBuf> {
    let modified = editor.documents().filter(|doc| doc.is_modified());
    modified
        .filter_map(|doc| doc.path())
        .filter(|path| paths.iter().any(|it| path.starts_with(it)))
        .map(ToOwned::to_owned)
        .collect()
}

fn unsaved_note(unsaved: &[PathBuf]) -> String {
    match unsaved {
        [] => String::new(),
        [_] => format!(" {} has unsaved changes.", list(unsaved)),
        _ => format!(" {} have unsaved changes.", list(unsaved)),
    }
}

impl Work {
    fn start(self, editor: &mut Editor) -> Option<Job> {
        let verb = self.verb;
        run_operations(editor, self.operations, move |editor, outcome| {
            finish(editor, verb, outcome);
        })
    }

    fn start_soon(self) {
        let start = move |editor: &mut Editor| self.start(editor);
        tokio::spawn(job::dispatch_callback(Callback::Followup(Box::new(start))));
    }
}

fn finish(editor: &mut Editor, verb: Verb, outcome: Outcome) {
    for (operation, err) in &outcome.failed {
        log::error!("{operation:?} failed: {err}");
    }
    match report(verb, &outcome) {
        Ok(message) => editor.set_status(message),
        Err(message) => editor.set_error(message),
    }
    let _ = editor.handlers.file_tree.send(FileTreeEvent::Refresh);

    let new = match outcome.done.last() {
        Some(
            FileOperation::Create { path: to, .. }
            | FileOperation::Copy { to, .. }
            | FileOperation::Move { to, .. },
        ) => Some(to.clone()),
        _ => None,
    };
    let refused = match verb {
        Verb::Trash => outcome.failed,
        _ => Vec::new(),
    };
    tokio::spawn(job::dispatch(move |editor, compositor| {
        if let Some(view) = compositor.find::<EditorView>() {
            view.file_tree.operations_done(editor, verb, new.as_deref());
        }
        if let Some(select) = confirm_without_trash(&refused) {
            compositor.replace_or_push(CONFIRM_ID, select);
        }
    }));
}

/// If moving something to the trash failed, the user can still delete it.
fn confirm_without_trash(refused: &[(FileOperation, io::Error)]) -> Option<ui::Select<Choice>> {
    let remaining = refused.iter().filter(|(it, _)| exists(it.subject()));
    let paths: Vec<_> = remaining.map(|(it, _)| it.subject()).collect();
    let (_, err) = refused.first().filter(|_| !paths.is_empty())?;
    let message = format!(
        "{} can't be moved to the trash: {err}. Delete permanently instead?",
        list(&paths)
    );
    Some(confirm(Question {
        message,
        choices: vec![Choice::delete(&paths)],
    }))
}

/// An answer to a question, and what to do then.
struct Choice {
    label: &'static str,
    work: Option<Work>,
}

impl Choice {
    fn delete(paths: &[impl AsRef<Path>]) -> Self {
        let delete = |path| FileOperation::delete(path, true);
        let operations = paths.iter().map(|path| delete(path.as_ref())).collect();
        Self {
            label: "Delete permanently",
            work: Some(Work {
                verb: Verb::Delete,
                operations,
            }),
        }
    }
}

impl menu::Item for Choice {
    type Data = ();

    fn format(&self, _data: &Self::Data) -> tui::widgets::Row<'_> {
        self.label.into()
    }
}

/// Something to ask before starting.
struct Question {
    message: String,
    choices: Vec<Choice>,
}

fn confirm(question: Question) -> ui::Select<Choice> {
    // First, because a stray Enter does no harm there.
    let cancel = Choice {
        label: "Cancel",
        work: None,
    };
    let choices = std::iter::once(cancel).chain(question.choices);
    ui::Select::new(question.message, choices, (), |_editor, choice, event| {
        if event == PromptEvent::Validate
            && let Some(work) = &choice.work
        {
            work.clone().start_soon();
        }
    })
}

/// Operations that put each source at its target. Only the first one for a target may replace
/// what was there, so that no source replaces another.
fn put(transfers: &[Transfer], verb: Verb, existing: Existing) -> Work {
    let mut used = HashSet::new();
    let operations = transfers.iter().map(|Transfer { from, to, is_taken }| {
        let existing = if *is_taken && used.insert(to) {
            existing
        } else {
            Existing::Keep
        };
        match verb {
            Verb::Copy => FileOperation::copy(from, to, existing),
            _ => FileOperation::r#move(from, to, existing),
        }
    });
    Work {
        verb,
        operations: operations.collect(),
    }
}

/// Asks before anything is replaced, if that is needed.
fn question(editor: &Editor, transfers: &[Transfer], verb: Verb) -> Option<Question> {
    let (taken, free): (Vec<_>, Vec<_>) = transfers.iter().cloned().partition(|it| it.is_taken);
    if taken.is_empty() {
        return None;
    }
    let targets: Vec<_> = taken.iter().map(|it| it.to.as_path()).collect();
    let is_folder = |path: &&Path| path.symlink_metadata().is_ok_and(|it| it.is_dir());
    let message = format!(
        "{} already exist{}.{} Replacing deletes {}.",
        list(&targets),
        if targets.len() == 1 { "s" } else { "" },
        unsaved_note(&unsaved(editor, &targets)),
        if targets.iter().any(is_folder) {
            "what is there, with everything in it"
        } else {
            "what is there"
        }
    );
    let mut choices = vec![Choice {
        label: "Replace",
        work: Some(put(transfers, verb, Existing::Replace)),
    }];
    if !free.is_empty() {
        choices.push(Choice {
            label: "Skip these, and do the others",
            work: Some(put(&free, verb, Existing::Keep)),
        });
    }
    Some(Question { message, choices })
}

/// Starts at once, or after asking.
fn transfer(cx: &mut compositor::Context, transfers: &[Transfer], verb: Verb) {
    match question(cx.editor, transfers, verb) {
        Some(question) => {
            // A prompt that this is called from closes the top layer first.
            cx.jobs.callback(async move {
                Ok(Callback::EditorCompositor(Box::new(
                    move |_editor, compositor| {
                        compositor.replace_or_push(CONFIRM_ID, confirm(question));
                    },
                )))
            });
        }
        None => {
            let work = put(transfers, verb, Existing::Keep);
            if let Some(job) = work.start(cx.editor) {
                cx.jobs.add(job);
            }
        }
    }
}

impl FileTreePanel {
    fn operations_done(&mut self, editor: &mut Editor, verb: Verb, new: Option<&Path>) {
        if verb == Verb::Move {
            // What wasn't moved can still be pasted somewhere else.
            self.clipboard = self.clipboard.take().and_then(|mut clipboard| {
                clipboard.paths.retain(|path| exists(path));
                (!clipboard.paths.is_empty()).then_some(clipboard)
            });
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if !matches!(verb, Verb::Create | Verb::Rename) {
            tree.clear_marks();
        }
        if let Some(new) = new {
            tree.clear_filter();
            tree.reveal(new);
        }
        self.request_folders(editor);
    }

    /// What to work on, or a message if there is nothing.
    fn targets(&self, editor: &mut Editor) -> Option<Vec<PathBuf>> {
        let targets = self.tree.as_ref()?.targets();
        if targets.is_empty() {
            editor.set_error("Select a file or folder in the workspace first");
            return None;
        }
        Some(targets)
    }

    pub(super) fn create(&self, cx: &mut Context) {
        let Some(tree) = &self.tree else {
            return;
        };
        let folder = tree.target_folder().to_owned();
        let shown = folder.strip_prefix(tree.root()).unwrap_or(&folder);
        let place = if shown.as_os_str().is_empty() {
            String::new()
        } else {
            format!(" in {}{MAIN_SEPARATOR}", shown.display())
        };
        let text = format!("new file{place}, or folder with / at the end: ");
        let create = move |cx: &mut compositor::Context, input: &str| {
            let path = folder.join(input);
            if exists(&path) {
                cx.editor.set_error(format!("'{input}' already exists"));
                return;
            }
            let is_dir = input.ends_with(std::path::is_separator);
            let work = Work {
                verb: Verb::Create,
                operations: vec![FileOperation::create(&path, is_dir, Existing::Keep)],
            };
            if let Some(job) = work.start(cx.editor) {
                cx.jobs.add(job);
            }
        };
        cx.push_layer(Box::new(prompt(text, create)));
    }

    /// Only for the selected item, because a name is for one.
    pub(super) fn rename(&self, cx: &mut Context) {
        let Some(row) = self.tree.as_ref().map(FileTree::selected_row) else {
            return;
        };
        let (Some(folder), Some(old_name), 1..) =
            (row.path.parent(), row.path.file_name(), row.depth)
        else {
            cx.editor.set_error("The workspace can't be renamed here");
            return;
        };
        let (from, folder) = (row.path.clone(), folder.to_owned());
        let old_name = old_name.to_string_lossy().into_owned();
        let line = old_name.clone();
        let rename = move |cx: &mut compositor::Context, input: &str| {
            // The name may not be valid text, so it must not be used unless it was changed.
            let to = move_target(&from, &folder.join(input));
            if input == old_name || to == from {
                return;
            }
            let transfers = [Transfer {
                from: from.clone(),
                is_taken: is_taken(&from, &to),
                to,
            }];
            transfer(cx, &transfers, Verb::Rename);
        };
        let prompt = prompt("rename to: ".to_owned(), rename).with_line(line, cx.editor);
        cx.push_layer(Box::new(prompt));
    }

    pub(super) fn copy(&mut self, editor: &mut Editor) {
        self.fill_clipboard(editor, false);
    }

    pub(super) fn cut(&mut self, editor: &mut Editor) {
        self.fill_clipboard(editor, true);
    }

    fn fill_clipboard(&mut self, editor: &mut Editor, is_cut: bool) {
        let Some(paths) = self.targets(editor) else {
            return;
        };
        let action = if is_cut { "move" } else { "copy" };
        editor.set_status(format!("p pastes {} here, to {action}", count(&paths)));
        self.clipboard = Some(Clipboard { paths, is_cut });
        if let Some(tree) = &mut self.tree {
            tree.clear_marks();
        }
    }

    pub(super) fn paste(&self, cx: &mut Context) {
        let (Some(tree), Some(clipboard)) = (&self.tree, &self.clipboard) else {
            cx.editor.set_error("Copy with y or cut with x first");
            return;
        };
        let missing: Vec<_> = clipboard.paths.iter().filter(|it| !exists(it)).collect();
        if !missing.is_empty() {
            let message = format!("No longer there: {}", list(&missing));
            cx.editor.set_error(message);
            return;
        }
        let verb = if clipboard.is_cut {
            Verb::Move
        } else {
            Verb::Copy
        };
        let folder = tree.target_folder();
        let transfers = transfers(&clipboard.paths, folder, !clipboard.is_cut, exists);
        if transfers.is_empty() {
            cx.editor.set_error("That is where it already is");
            return;
        }
        let mut cx = compositor::Context {
            editor: cx.editor,
            jobs: cx.jobs,
            scroll: None,
        };
        transfer(&mut cx, &transfers, verb);
    }

    pub(super) fn trash(&self, cx: &mut Context) {
        let Some(targets) = self.targets(cx.editor) else {
            return;
        };
        if !has_trash() {
            self.ask_to_delete(cx, &targets, "There is no trash over SSH. ");
            return;
        }
        let work = Work {
            verb: Verb::Trash,
            operations: targets.iter().map(|it| FileOperation::trash(it)).collect(),
        };
        let unsaved = unsaved(cx.editor, &targets);
        if unsaved.is_empty() {
            if let Some(job) = work.start(cx.editor) {
                cx.jobs.add(job);
            }
            return;
        }
        let message = format!(
            "Move {} to the trash?{}",
            list(&targets),
            unsaved_note(&unsaved)
        );
        let choice = Choice {
            label: "Move to trash",
            work: Some(work),
        };
        let question = Question {
            message,
            choices: vec![choice],
        };
        cx.replace_or_push_layer(CONFIRM_ID, confirm(question));
    }

    pub(super) fn delete(&self, cx: &mut Context) {
        if let Some(targets) = self.targets(cx.editor) {
            self.ask_to_delete(cx, &targets, "");
        }
    }

    fn ask_to_delete(&self, cx: &mut Context, targets: &[PathBuf], reason: &str) {
        let message = format!(
            "{reason}Delete {} permanently? This can't be undone.{}",
            list(targets),
            unsaved_note(&unsaved(cx.editor, targets))
        );
        let question = Question {
            message,
            choices: vec![Choice::delete(targets)],
        };
        cx.replace_or_push_layer(CONFIRM_ID, confirm(question));
    }

    pub(super) fn copy_path(&self, editor: &mut Editor) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut paths = tree.targets();
        if paths.is_empty() {
            paths.push(tree.root().to_owned());
        }
        let text: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
        match editor.registers.write('+', vec![text.join("\n")]) {
            Ok(()) => editor.set_status(format!("Copied the path of {}", count(&paths))),
            Err(err) => editor.set_error(err.to_string()),
        }
    }
}

/// Asks for a name, and calls `accept` if one is given.
fn prompt(text: String, accept: impl Fn(&mut compositor::Context, &str) + 'static) -> Prompt {
    Prompt::new(
        text.into(),
        None,
        |_editor, _input| Vec::new(),
        move |cx, input, event| {
            if event == PromptEvent::Validate && !input.is_empty() {
                accept(cx, input);
            }
        },
    )
}

#[cfg(test)]
mod test {
    use super::*;

    fn outcome(done: &[&str], failed: &[&str]) -> Outcome {
        let operation = |name: &&str| FileOperation::trash(Path::new(name));
        let fail = |name| (operation(name), io::Error::other("no"));
        Outcome {
            done: done.iter().map(operation).collect(),
            failed: failed.iter().map(fail).collect(),
        }
    }

    #[test]
    fn reports_what_succeeded_and_what_failed() {
        let report = |done: &[&str], failed: &[&str]| report(Verb::Trash, &outcome(done, failed));
        assert_eq!(report(&["a"], &[]).unwrap(), "Moved 'a' to the trash");
        assert_eq!(
            report(&["a", "b"], &[]).unwrap(),
            "Moved 2 items to the trash"
        );
        assert_eq!(report(&[], &["a"]).unwrap_err(), "Failed: 'a' (no)");
        assert_eq!(
            report(&["a", "b"], &["c", "d", "e", "f", "g"]).unwrap_err(),
            "Moved 'a' and 'b' to the trash, but failed: 'c' (no); 'd' (no); 'e' (no); 2 more"
        );
    }

    #[test]
    fn lists_a_few_names() {
        assert_eq!(list(&["x/a"]), "'a'");
        assert_eq!(list(&["a", "b", "c"]), "'a', 'b' and 'c'");
        assert_eq!(list(&["a", "b", "c", "d", "e"]), "'a', 'b', 'c' and 2 more");
    }

    #[test]
    fn only_the_first_of_two_with_the_same_target_replaces() {
        let transfer = |from: &str| Transfer {
            from: from.into(),
            to: "to/a".into(),
            is_taken: true,
        };
        let transfers = [transfer("x/a"), transfer("y/a")];
        let work = put(&transfers, Verb::Move, Existing::Replace);
        let existing: Vec<_> = work
            .operations
            .iter()
            .map(|operation| match operation {
                FileOperation::Move { existing, .. } => *existing,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(existing, [Existing::Replace, Existing::Keep]);
    }
}
