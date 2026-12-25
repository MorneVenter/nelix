use std::fmt::Write;
use std::io::BufReader;
use std::ops;

use crate::job::Job;

use super::*;

use nelix_core::command_line::{Args, Flag, Signature, Token, TokenKind};
use nelix_core::fuzzy::fuzzy_match;
use nelix_core::indent::MAX_INDENT;
use nelix_core::line_ending;
use nelix_stdx::path::home_dir;
use nelix_view::document::{DEFAULT_LANGUAGE_NAME, read_to_string};
use nelix_view::editor::{CloseError, ConfigEvent, settings::Setting};
use nelix_view::expansion;
use nelix_view::file_operations::{Existing, FileOperation, is_taken, move_target};
use serde_json::Value;
use ui::completers::{self, Completer};

mod buffers;
pub(crate) mod command_prompt;
mod config;
mod debugger;
mod directories;
mod document_options;
mod formatting;
mod inspecting;
mod language_servers;
pub(crate) mod list;
mod registers;
mod reloading;
mod shell_commands;
mod trust;
pub(crate) mod writing;

use buffers::{
    buffer_close, buffer_close_all, buffer_close_by_ids_impl, buffer_close_others, buffer_next,
    buffer_previous, force_buffer_close, force_buffer_close_all, force_buffer_close_others,
    force_move_buffer, hsplit, hsplit_new, move_buffer, new_file, open, vsplit, vsplit_new,
};
use config::{
    get_option, open_config, open_settings, open_workspace_config, refresh_config, set_option,
    theme, toggle_option,
};
use debugger::{debug_eval, debug_remote, debug_start};
use directories::{
    change_current_directory, pop_directory, push_directory, show_current_directory,
    show_directory_stack,
};
use document_options::{language, set_encoding, set_indent_style, set_line_ending};
use formatting::{format, reflow, sort};
use inspecting::{
    get_character_info, tree_sitter_highlight_name, tree_sitter_layers, tree_sitter_scopes,
    tree_sitter_subtree,
};
use language_servers::{lsp_restart, lsp_stop, lsp_workspace_command};
pub use list::{TYPABLE_COMMAND_LIST, TYPABLE_COMMAND_MAP};
use list::{WRITE_NO_CODE_ACTIONS_FLAG, WRITE_NO_FORMAT_FLAG};
use registers::{
    clear_register, paste_clipboard_after, paste_clipboard_before, paste_primary_clipboard_after,
    paste_primary_clipboard_before, replace_selections_with_clipboard,
    replace_selections_with_primary_clipboard, set_register, show_clipboard_provider,
    yank_diagnostic, yank_joined, yank_joined_to_clipboard, yank_joined_to_primary_clipboard,
    yank_main_selection_to_clipboard, yank_main_selection_to_primary_clipboard,
};
use reloading::{reload, reload_all};
use shell_commands::{append_output, insert_output, pipe, pipe_to, run_shell_command};
use trust::{doc_trust_full, exclude_workspace, trust_workspace, untrust_workspace};
use writing::{
    cquit, exit, force_cquit, force_exit, force_quit, force_quit_all, force_write, force_write_all,
    force_write_all_quit, force_write_buffer_close, force_write_quit, quit, quit_all, update,
    write, write_all, write_all_quit, write_buffer_close, write_quit,
};

#[derive(Clone)]
pub struct TypableCommand {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub doc: &'static str,
    // params, flags, helper, completer
    pub fun: fn(&mut compositor::Context, Args, PromptEvent) -> anyhow::Result<()>,
    /// What completion methods, if any, does this command have?
    pub completer: CommandCompleter,
    pub signature: Signature,
}

#[derive(Clone)]
pub struct CommandCompleter {
    // Arguments with specific completion methods based on their position.
    positional_args: &'static [Completer],

    // All remaining arguments will use this completion method, if set.
    var_args: Completer,
}

impl CommandCompleter {
    const fn none() -> Self {
        Self {
            positional_args: &[],
            var_args: completers::none,
        }
    }

    const fn positional(completers: &'static [Completer]) -> Self {
        Self {
            positional_args: completers,
            var_args: completers::none,
        }
    }

    const fn all(completer: Completer) -> Self {
        Self {
            positional_args: &[],
            var_args: completer,
        }
    }

    fn for_argument_number(&self, n: usize) -> &Completer {
        match self.positional_args.get(n) {
            Some(completer) => completer,
            _ => &self.var_args,
        }
    }
}

fn earlier(cx: &mut compositor::Context, args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let uk = args.join(" ").parse::<UndoKind>().map_err(|s| anyhow!(s))?;

    let (view, doc) = current!(cx.editor);
    let success = doc.earlier(view, uk);
    if !success {
        cx.editor.set_status("Already at oldest change");
    }

    Ok(())
}

fn later(cx: &mut compositor::Context, args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let uk = args.join(" ").parse::<UndoKind>().map_err(|s| anyhow!(s))?;
    let (view, doc) = current!(cx.editor);
    let success = doc.later(view, uk);
    if !success {
        cx.editor.set_status("Already at newest change");
    }

    Ok(())
}

fn tutor(cx: &mut compositor::Context, _args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let path = nelix_loader::runtime_file(Path::new("tutor"));
    cx.editor.open(&path, Action::Replace)?;
    // Unset path to prevent accidentally saving to the original tutor file.
    doc_mut!(cx.editor).set_path(None);
    Ok(())
}

fn abort_goto_line_number_preview(cx: &mut compositor::Context) {
    if let Some((last_selection, last_folds)) = cx.editor.last_selection.take() {
        let scrolloff = cx.editor.config().scrolloff;

        let (view, doc) = current!(cx.editor);
        doc.restore_folds(view.id, &last_folds);
        doc.set_selection(view.id, last_selection);
        view.ensure_cursor_in_view(doc, scrolloff);
    }
}

fn update_goto_line_number_preview(cx: &mut compositor::Context, args: Args) -> anyhow::Result<()> {
    let (_, folds) = cx.editor.last_selection.get_or_insert_with(|| {
        let (view, doc) = current!(cx.editor);
        (doc.selection(view.id).clone(), doc.folds_snapshot(view.id))
    });
    let folds = folds.clone();

    let scrolloff = cx.editor.config().scrolloff;
    let line = args[0].parse::<usize>()?;
    // Only the folds at the line that is typed now stay open.
    let (view, doc) = current!(cx.editor);
    doc.restore_folds(view.id, &folds);
    goto_line_without_jumplist(
        cx.editor,
        NonZeroUsize::new(line),
        if cx.editor.mode == Mode::Select {
            Movement::Extend
        } else {
            Movement::Move
        },
    );

    let (view, doc) = current!(cx.editor);
    view.ensure_cursor_in_view(doc, scrolloff);

    Ok(())
}

pub(super) fn goto_line_number(
    cx: &mut compositor::Context,
    args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    match event {
        PromptEvent::Abort => abort_goto_line_number_preview(cx),
        PromptEvent::Validate => {
            // If we are invoked directly via a keybinding, Validate is
            // sent without any prior Update events. Ensure the cursor
            // is moved to the appropriate location.
            update_goto_line_number_preview(cx, args)?;

            let (last_selection, _) = cx
                .editor
                .last_selection
                .take()
                .expect("update_goto_line_number_preview should always set last_selection");

            let (view, doc) = current!(cx.editor);
            view.push_jump_to(doc, last_selection);
        }

        // When a user hits backspace and there are no numbers left,
        // we can bring them back to their original selection. If they
        // begin typing numbers again, we'll start a new preview session.
        PromptEvent::Update if args.is_empty() => abort_goto_line_number_preview(cx),
        PromptEvent::Update => update_goto_line_number_preview(cx, args)?,
    }

    Ok(())
}

fn open_log(cx: &mut compositor::Context, _args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    cx.editor.open(&nelix_loader::log_file(), Action::Replace)?;
    Ok(())
}

fn reset_diff_change(
    cx: &mut compositor::Context,
    _args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let editor = &mut cx.editor;
    let scrolloff = editor.config().scrolloff;

    let (view, doc) = current!(editor);
    let Some(handle) = doc.diff_handle() else {
        bail!("Diff is not available in the current buffer")
    };

    let diff = handle.load();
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
    cx.editor.set_status(format!(
        "Reset {changes} change{}",
        if changes == 1 { "" } else { "s" }
    ));
    Ok(())
}

fn redraw(cx: &mut compositor::Context, _args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let callback = Box::pin(async move {
        let call: job::Callback =
            job::Callback::EditorCompositor(Box::new(|_editor, compositor| {
                compositor.need_full_redraw();
            }));

        Ok(call)
    });

    cx.jobs.callback(callback);

    Ok(())
}

fn read(cx: &mut compositor::Context, args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let scrolloff = cx.editor.config().scrolloff;
    let (view, doc) = current!(cx.editor);

    let filename = args.first().unwrap();
    let path = nelix_stdx::path::expand_tilde(PathBuf::from(filename.to_string()));

    ensure!(
        path.exists() && path.is_file(),
        "path is not a file: {:?}",
        path
    );

    let file = std::fs::File::open(path).map_err(|err| anyhow!("error opening file: {}", err))?;
    let mut reader = BufReader::new(file);
    let (contents, _, _) = read_to_string(&mut reader, Some(doc.encoding()))
        .map_err(|err| anyhow!("error reading file: {}", err))?;
    let contents = Tendril::from(contents);
    let selection = doc.selection(view.id);
    let transaction = Transaction::insert(doc.text(), selection, contents);
    doc.apply(&transaction, view.id);
    doc.append_changes_to_history(view);
    view.ensure_cursor_in_view(doc, scrolloff);

    Ok(())
}

fn echo(cx: &mut compositor::Context, args: Args, event: PromptEvent) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let output = args.into_iter().fold(String::new(), |mut acc, arg| {
        if !acc.is_empty() {
            acc.push(' ');
        }
        acc.push_str(&arg);
        acc
    });
    cx.editor.set_status(output);

    Ok(())
}

fn noop(_cx: &mut compositor::Context, _args: Args, _event: PromptEvent) -> anyhow::Result<()> {
    Ok(())
}
