//! Comparing a file with an older version, side by side or in one column.

use anyhow::ensure;
use nelix_core::{diff::unified_diff, encoding::Encoding};
use nelix_vcs::FileVersion;
use nelix_view::{
    comparison::{NewText, Versions},
    document::from_reader,
};
use tui::text::Span;

use super::*;

/// Shows the differences between two versions of the current file, if there are any.
pub(crate) fn show_comparison(editor: &mut Editor, versions: Versions) {
    editor.end_comparison();
    let (old, new) = (&versions.old, &versions.new);
    let (new, new_title) = match new {
        NewText::Document => {
            let doc = doc!(editor);
            (doc.text().clone(), doc.display_name().into_owned())
        }
        NewText::Fixed(text, title) => (text.clone(), title.clone()),
    };
    if *old == new {
        editor.set_status(format!("{new_title} is the same as {}", versions.old_title));
        return;
    }
    if editor.can_compare_side_by_side() {
        editor.compare(versions);
        return;
    }
    let old_title = &versions.old_title;
    let diff = unified_diff(old, &new);
    let diff = format!("--- {old_title}\n+++ {new_title}\n{diff}");
    let title = format!("{new_title} (diff)");
    editor.show_text(Rope::from(diff), title, "diff", Action::Replace);
    editor.set_status("Not wide enough for two sides. Ctrl-o goes back to the file");
}

/// Shows what changed since the last commit, or ends a comparison.
pub(super) fn compare_with_last_commit(cx: &mut Context) {
    if cx.editor.end_comparison() {
        return;
    }
    let doc = doc!(cx.editor);
    let Some(diff) = doc.diff_handle() else {
        cx.editor
            .set_error("Git doesn't know this file, or it isn't in a repository");
        return;
    };
    let versions = Versions {
        old: diff.load().diff_base().clone(),
        old_title: title(doc.path().unwrap_or(Path::new("")), "last commit"),
        new: NewText::Document,
    };
    show_comparison(cx.editor, versions);
}

/// Lets the user pick a commit that changed the file, to compare the file with it.
pub(super) fn file_history(cx: &mut Context) {
    // In a comparison, this is about the file and not about an old version of it.
    cx.editor.end_comparison();
    let doc = doc!(cx.editor);
    let Some(path) = doc.path().map(Path::to_owned) else {
        cx.editor.set_error("This buffer has no file yet");
        return;
    };
    let doc_id = doc.id();
    let encoding = doc.encoding();
    let trust_full = git::is_trusted(cx.editor, doc);
    let providers = cx.editor.diff_providers.clone();

    let columns = [
        PickerColumn::new("date", |version: &FileVersion, _: &Style| {
            version.commit.date.as_str().into()
        }),
        PickerColumn::new("author", |version: &FileVersion, _: &Style| {
            version.commit.author.as_str().into()
        }),
        PickerColumn::new("message", |version: &FileVersion, _: &Style| {
            version.commit.title.as_str().into()
        }),
        PickerColumn::new("commit", |version: &FileVersion, dimmed: &Style| {
            Span::styled(version.commit.short_id.clone(), *dimmed).into()
        }),
    ];
    let compare = {
        let (path, providers) = (path.clone(), providers.clone());
        move |cx: &mut compositor::Context, version: &FileVersion, _action| {
            let (path, providers, version) = (path.clone(), providers.clone(), version.clone());
            load(cx.jobs, move || {
                let text = providers.text_in_commit(&path, trust_full, &version)?;
                let old = decode(&text, encoding)?;
                Ok(move |editor: &mut Editor| {
                    let doc = doc!(editor);
                    // The user may have gone somewhere else.
                    if doc.id() != doc_id {
                        return;
                    }
                    let versions = Versions {
                        old,
                        old_title: title(&version.path, &version.commit.short_id),
                        new: NewText::Document,
                    };
                    show_comparison(editor, versions);
                })
            });
        }
    };
    let dimmed = cx.editor.theme.get("ui.text.inactive");
    let picker = Picker::new(
        columns,
        2, // message
        [],
        dimmed,
        compare,
    );
    let injector = picker.injector();
    tokio::task::spawn_blocking(move || {
        let found = |version| injector.push(version).is_ok();
        if let Err(err) = providers.history(&path, trust_full, found) {
            job::dispatch_blocking(move |editor, _| editor.set_error(err.to_string()));
        }
    });
    cx.push_layer(Box::new(overlaid(picker)));
}

/// Shows what a commit changed in a file.
pub(super) fn show_commit(
    cx: &mut compositor::Context,
    doc_id: DocumentId,
    path: PathBuf,
    version: FileVersion,
) {
    let Some(doc) = cx.editor.document(doc_id) else {
        return;
    };
    let encoding = doc.encoding();
    let trust_full = git::is_trusted(cx.editor, doc);
    let providers = cx.editor.diff_providers.clone();
    load(cx.jobs, move || {
        let diff = providers.commit_diff(&path, trust_full, &version)?;
        let new = decode(&diff.after, encoding)?;
        let old = decode(&diff.before.unwrap_or_default(), encoding)?;
        Ok(move |editor: &mut Editor| {
            if doc!(editor).id() != doc_id {
                return;
            }
            let id = &version.commit.short_id;
            let versions = Versions {
                old,
                old_title: title(&version.path, &format!("before {id}")),
                new: NewText::Fixed(new, title(&version.path, id)),
            };
            show_comparison(editor, versions);
        })
    });
}

/// The title of a version of a file. The folder is left out, because both sides have little room.
pub(crate) fn title(path: &Path, what: &str) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    format!("{} ({what})", name.to_string_lossy())
}

fn decode(mut text: &[u8], encoding: &'static Encoding) -> anyhow::Result<Rope> {
    ensure!(
        !text.iter().take(8000).any(|&byte| byte == 0) || encoding != nelix_core::encoding::UTF_8,
        "This version isn't text"
    );
    Ok(from_reader(&mut text, Some(encoding))?.0)
}

/// Reads something from git in the background, and then shows it.
fn load<F>(jobs: &mut Jobs, read: impl FnOnce() -> anyhow::Result<F> + Send + 'static)
where
    F: FnOnce(&mut Editor) + Send + 'static,
{
    let result = tokio::task::spawn_blocking(read);
    jobs.callback(async move {
        let show = result.await??;
        let show = move |editor: &mut Editor, _: &mut Compositor| show(editor);
        Ok(job::Callback::EditorCompositor(Box::new(show)))
    });
}
