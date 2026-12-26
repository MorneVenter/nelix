//! What the git menu does with changes: staging and unstaging them, undoing them, and choosing
//! what to keep of a conflict.

use std::sync::{Arc, atomic::AtomicBool};

use anyhow::{Context as _, bail, ensure};
use nelix_core::conflicts::Side;
use nelix_loader::workspace_trust::TrustQuery;
use nelix_vcs::{FileVersion, partial::line_before};
use nelix_view::document::{StagingAction, VersionControl};

use super::*;

pub(super) fn stage_changes(cx: &mut Context) {
    change_index(cx, StagingAction::StageChanges);
}

pub(super) fn stage_file(cx: &mut Context) {
    change_index(cx, StagingAction::StageFile);
}

pub(super) fn unstage_changes(cx: &mut Context) {
    change_index(cx, StagingAction::UnstageChanges);
}

pub(super) fn unstage_file(cx: &mut Context) {
    change_index(cx, StagingAction::UnstageFile);
}

/// Whether git may do everything in the workspace of a document.
pub(super) fn is_trusted(editor: &Editor, doc: &Document) -> bool {
    let trust = &editor.workspace_trust;
    trust
        .query(doc.workspace_root(), TrustQuery::Git)
        .is_trusted()
}

fn change_index(cx: &mut Context, action: StagingAction) {
    let (view, doc) = current_ref!(cx.editor);
    if !is_trusted(cx.editor, doc) {
        cx.editor.set_error(
            "Staging runs git, which needs a trusted workspace. Trust it with :workspace-trust",
        );
        return;
    }
    let staging = match doc.staging(view.id, action) {
        Ok(staging) => staging,
        Err(err) => {
            cx.editor.set_error(err.to_string());
            return;
        }
    };
    let doc_id = doc.id();
    let providers = cx.editor.diff_providers.clone();
    let work = tokio::task::spawn_blocking(move || {
        let path = staging.path().clone();
        let message = staging.run(&providers)?;
        let version_control = VersionControl::read(&providers, &path, true);
        anyhow::Ok((path, message, version_control))
    });
    // Holds back keys such as `:q` until git is done.
    cx.jobs.foreground.start("git".into(), move |_| async move {
        let result = work.await?;
        let finish = move |_: &mut Compositor, cx: &mut compositor::Context| {
            let (path, message, version_control) = match result {
                Ok(done) => done,
                Err(err) => {
                    cx.editor.set_error(err.to_string());
                    return;
                }
            };
            if let Some(doc) = cx.editor.document_mut(doc_id)
                && doc.path() == Some(&path)
            {
                doc.set_version_control(version_control);
            }
            cx.editor.set_status(message);
        };
        Ok(Box::new(finish) as job::Finish)
    });
}

pub(super) fn undo_change(cx: &mut Context) {
    match undo_changes(cx.editor) {
        Ok(message) => cx.editor.set_status(message),
        Err(err) => cx.editor.set_error(err.to_string()),
    }
}

/// Makes the selected changes the same as in the last commit again, or as on the other side of a
/// diff. Returns what to tell the user.
pub(super) fn undo_changes(editor: &mut Editor) -> anyhow::Result<String> {
    let scrolloff = editor.config().scrolloff;
    let (view, doc) = current!(editor);
    if doc.is_fixed() {
        bail!("This is an old version, which can't be edited");
    }
    let Some(handle) = doc.shown_diff() else {
        bail!("Diff is not available in the current buffer")
    };

    let diff = handle.load();
    if diff.doc() != doc.text() {
        bail!("The changes are still being compared, try again");
    }
    let doc_text = doc.text().slice(..);
    let diff_base = diff.diff_base();
    let mut changes = 0;

    let transaction = Transaction::change(
        doc.text(),
        diff.hunks_intersecting_line_ranges(doc.selection(view.id).line_ranges(doc_text))
            .map(|hunk| {
                changes += 1;
                let start = diff_base.line_to_char(hunk.before.start as usize);
                let end = diff_base.line_to_char(hunk.before.end as usize);
                let text: Tendril = diff_base.slice(start..end).chunks().collect();
                (
                    doc_text.line_to_char(hunk.after.start as usize),
                    doc_text.line_to_char(hunk.after.end as usize),
                    (!text.is_empty()).then_some(text),
                )
            }),
    );
    if changes == 0 {
        bail!("There are no changes under any selection");
    }

    drop(diff); // make borrow check happy
    doc.apply(&transaction, view.id);
    doc.append_changes_to_history(view);
    view.ensure_cursor_in_view(doc, scrolloff);
    let plural = if changes == 1 { "" } else { "s" };
    Ok(format!("Reset {changes} change{plural}"))
}

pub(super) fn keep_ours(cx: &mut Context) {
    resolve_conflicts(cx.editor, Side::Ours);
}

pub(super) fn keep_theirs(cx: &mut Context) {
    resolve_conflicts(cx.editor, Side::Theirs);
}

pub(super) fn keep_both(cx: &mut Context) {
    resolve_conflicts(cx.editor, Side::Both);
}

fn resolve_conflicts(editor: &mut Editor, side: Side) {
    let scrolloff = editor.config().scrolloff;
    let (view, doc) = current!(editor);
    doc.look_for_conflicts();
    let lines: Vec<_> = doc
        .selection(view.id)
        .line_ranges(doc.text().slice(..))
        .collect();
    let Some(change) = doc.resolve_conflicts(&lines, side) else {
        let message = match doc.conflicts().is_empty() {
            true => "There are no conflicts in this file",
            false => "There is no conflict here, ]n goes to the next one",
        };
        editor.set_error(message);
        return;
    };
    doc.apply(&change, view.id);
    doc.append_changes_to_history(view);
    view.ensure_cursor_in_view(doc, scrolloff);
    let message = match doc.conflicts().len() {
        0 => {
            "That was the last conflict in this file. Stage the file to mark it as resolved".into()
        }
        1 => "1 conflict left in this file".into(),
        count => format!("{count} conflicts left in this file"),
    };
    editor.set_status(message);
}

pub(super) fn goto_next_conflict(cx: &mut Context) {
    goto_conflict(cx, Direction::Forward);
}

pub(super) fn goto_prev_conflict(cx: &mut Context) {
    goto_conflict(cx, Direction::Backward);
}

fn goto_conflict(cx: &mut Context, direction: Direction) {
    let count = cx.count();
    let motion = move |editor: &mut Editor| {
        let (view, doc) = current!(editor);
        doc.look_for_conflicts();
        let conflicts = doc.conflicts();
        if conflicts.is_empty() {
            editor.set_status("There are no conflicts in this file");
            return;
        }
        let text = doc.text().slice(..);
        let mut found = false;
        let selection = doc.selection(view.id).clone().transform(|range| {
            let line = range.cursor_line(text);
            let index = match direction {
                Direction::Forward => {
                    let next = conflicts.partition_point(|it| it.lines.start <= line);
                    (next < conflicts.len()).then(|| (next + count - 1).min(conflicts.len() - 1))
                }
                Direction::Backward => conflicts
                    .partition_point(|it| it.lines.start < line)
                    .checked_sub(1)
                    .map(|last| last.saturating_sub(count - 1)),
            };
            let Some(index) = index else {
                return range;
            };
            found = true;
            let start = text.line_to_char(conflicts[index].lines.start);
            range.put_cursor(text, start, editor.mode == Mode::Select)
        });
        if !found {
            editor.set_status("There are no more conflicts in this direction");
            return;
        }
        push_jump(view, doc);
        doc.set_selection(view.id, selection);
    };
    cx.editor.apply_motion(motion);
}

/// Shows which commit the line of the cursor comes from.
pub(super) fn blame_line(cx: &mut Context) {
    let (view, doc) = current_ref!(cx.editor);
    let (Some(path), Some(diff)) = (doc.path(), doc.diff_handle()) else {
        cx.editor
            .set_error("Git doesn't know this file, or it isn't in a repository");
        return;
    };
    let path = path.to_owned();
    let doc_id = doc.id();
    let text = doc.text().clone();
    let base = diff.load().diff_base().clone();
    let line = doc.selection(view.id).primary().cursor_line(text.slice(..));
    let trust_full = is_trusted(cx.editor, doc);
    let providers = cx.editor.diff_providers.clone();
    let is_canceled = Arc::new(AtomicBool::new(false));
    cx.push_layer(Box::new(ui::Blame::popup(is_canceled.clone())));

    tokio::task::spawn_blocking(move || {
        let find = || -> anyhow::Result<FileVersion> {
            let line = line_before(&base, &text, line as u32)
                .context("The file is too large")?
                .context("This line isn't committed yet")?;
            // The end of the text can look like a line of its own.
            let is_there = base
                .get_line(line as usize)
                .is_some_and(|it| it.len_chars() > 0);
            ensure!(is_there, "There is no text on this line");
            providers.blame(&path, trust_full, line, &is_canceled)
        };
        let result = find();
        job::dispatch_blocking(move |editor, compositor| {
            // It may be closed, or another one for another line.
            if let Some(popup) = compositor.find_id::<ui::Popup<ui::Blame>>(ui::Blame::ID)
                && popup.contents().is_for(&is_canceled)
            {
                popup
                    .contents_mut()
                    .finish(result, &editor.theme, |version| {
                        Box::new(move |_, cx| show_commit(cx, doc_id, path, version))
                    });
            }
        });
    });
}
