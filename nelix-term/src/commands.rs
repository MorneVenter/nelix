mod case;
mod comments;
pub(crate) mod comparing;
pub(crate) mod dap;
mod deleting;
mod file_tree;
pub(crate) mod files;
mod find;
mod folding;
mod formatting;
mod git;
mod goto;
mod history;
mod indentation;
pub mod insert;
mod joining;
mod jumps;
mod labels;
mod lines;
mod links;
pub(crate) mod lsp;
mod macros;
mod modes;
mod motion;
mod moving_lines;
mod new_lines;
mod nodes;
mod numbers;
mod pairs;
mod pickers;
mod registers;
mod selections;
mod shell;
mod snippets;
pub(crate) mod syntax;
pub(crate) mod typed;
pub(crate) mod views;
pub(crate) mod yank;

use case::*;
use comments::*;
use comparing::*;
pub use dap::*;
use deleting::*;
use file_tree::file_tree;
use find::*;
pub(crate) use folding::toggle_fold_at_header;
use folding::*;
use formatting::*;
use futures_util::FutureExt;
use git::*;
use goto::*;
use history::*;
use indentation::*;
use joining::*;
use jumps::*;
use labels::*;
use lines::*;
use links::*;
pub use lsp::*;
use macros::*;
use modes::*;
use motion::*;
use moving_lines::*;
use nelix_event::status;
use nelix_stdx::{
    path::{self, find_paths},
    rope::{self, RopeSliceExt},
};
use nelix_vcs::{ChangeKind, FileChange, Hunk};
pub use new_lines::Open;
use new_lines::*;
use nodes::*;
use numbers::*;
use pairs::*;
use pickers::*;
use registers::*;
use selections::*;
use shell::*;
use snippets::*;
pub use syntax::*;
use tui::{
    text::{Span, Spans},
    widgets::Cell,
};
pub use typed::{command_prompt::*, *};
use views::*;
use yank::*;

use nelix_core::{
    Deletion, LineEnding, Position, Range, Rope, RopeReader, RopeSlice, Selection, SmallVec,
    Syntax, Tendril, Transaction, char_idx_at_visual_offset,
    chars::char_is_word,
    column_at_pos,
    command_line::{self, Args},
    comment,
    doc_formatter::TextFormat,
    encoding, find_workspace,
    graphemes::{self, next_grapheme_boundary},
    history::UndoKind,
    increment,
    indent::{self, IndentStyle},
    line_ending::{get_line_ending, get_line_ending_of_str, line_end_char_index},
    match_brackets,
    movement::{self, Direction, move_by_rows},
    object, pos_at_column, pos_at_coords,
    regex::{self, Regex},
    search::{self},
    selection, surround,
    syntax::config::{BlockCommentToken, LanguageServerFeature},
    text_annotations::{Overlay, TextAnnotations},
    textobject,
    unicode::width::UnicodeWidthChar,
    visual_offset_from_block,
};
use nelix_view::{
    Document, DocumentId, Editor, ViewId,
    document::{FormatterError, Mode, SCRATCH_BUFFER_NAME},
    editor::{Action, Motion},
    expansion,
    info::Info,
    input::KeyEvent,
    keyboard::KeyCode,
    theme::Style,
    tree,
    view::{Jump, View},
};

use anyhow::{Context as _, anyhow, bail, ensure};
use arc_swap::access::DynAccess;
use insert::*;
use movement::Movement;

use crate::{
    compositor::{self, Component, Compositor},
    filter_picker_entry,
    job::Callback,
    ui::{self, Picker, PickerColumn, Popup, Prompt, PromptEvent, overlay::overlaid},
};

use crate::job::{self, Jobs};
use std::{
    char::{ToLowercase, ToUppercase},
    cmp::Ordering,
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
    future::Future,
    io::Read,
    num::NonZeroUsize,
};

use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

use nelix_stdx::Url;
use serde::de::{self, Deserialize, Deserializer};
use std::sync::LazyLock;

use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, SearcherBuilder, sinks};
use ignore::{DirEntry, WalkBuilder};

pub type OnKeyCallback = Box<dyn FnOnce(&mut Context, KeyEvent)>;
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum OnKeyCallbackKind {
    PseudoPending,
    Fallback,
}

pub struct Context<'a> {
    pub register: Option<char>,
    pub count: Option<NonZeroUsize>,
    pub editor: &'a mut Editor,

    pub callback: Vec<crate::compositor::Callback>,
    pub on_next_key_callback: Option<(OnKeyCallback, OnKeyCallbackKind)>,
    pub jobs: &'a mut Jobs,
}

impl Context<'_> {
    /// Push a new component onto the compositor.
    pub fn push_layer(&mut self, component: Box<dyn Component>) {
        self.callback
            .push(Box::new(|compositor: &mut Compositor, _| {
                compositor.push(component)
            }));
    }

    /// Call `replace_or_push` on the Compositor
    pub fn replace_or_push_layer<T: Component>(&mut self, id: &'static str, component: T) {
        self.callback
            .push(Box::new(move |compositor: &mut Compositor, _| {
                compositor.replace_or_push(id, component);
            }));
    }

    #[inline]
    pub fn on_next_key(
        &mut self,
        on_next_key_callback: impl FnOnce(&mut Context, KeyEvent) + 'static,
    ) {
        self.on_next_key_callback = Some((
            Box::new(on_next_key_callback),
            OnKeyCallbackKind::PseudoPending,
        ));
    }

    #[inline]
    pub fn on_next_key_fallback(
        &mut self,
        on_next_key_callback: impl FnOnce(&mut Context, KeyEvent) + 'static,
    ) {
        self.on_next_key_callback =
            Some((Box::new(on_next_key_callback), OnKeyCallbackKind::Fallback));
    }

    #[inline]
    pub fn callback<T, F>(
        &mut self,
        call: impl Future<Output = nelix_lsp::Result<T>> + 'static + Send,
        callback: F,
    ) where
        T: Send + 'static,
        F: FnOnce(&mut Editor, &mut Compositor, T) + Send + 'static,
    {
        self.jobs.callback(make_job_callback(call, callback));
    }

    /// Returns 1 if no explicit count was provided
    #[inline]
    pub fn count(&self) -> usize {
        self.count.map_or(1, |v| v.get())
    }
}

#[inline]
fn make_job_callback<T, F>(
    call: impl Future<Output = nelix_lsp::Result<T>> + 'static + Send,
    callback: F,
) -> std::pin::Pin<Box<impl Future<Output = Result<Callback, anyhow::Error>>>>
where
    T: Send + 'static,
    F: FnOnce(&mut Editor, &mut Compositor, T) + Send + 'static,
{
    Box::pin(async move {
        let response = call.await?;
        let call: job::Callback = Callback::EditorCompositor(Box::new(
            move |editor: &mut Editor, compositor: &mut Compositor| {
                callback(editor, compositor, response)
            },
        ));
        Ok(call)
    })
}

use nelix_view::{Align, align_view};

/// MappableCommands are commands that can be bound to keys, executable in
/// normal, insert or select mode.
///
/// There are three kinds:
///
/// * Static: commands usually bound to keys and used for editing, movement,
///   etc., for example `move_char_left`.
/// * Typable: commands executable from command mode, prefixed with a `:`,
///   for example `:write!`.
/// * Macro: a sequence of keys to execute, for example `@miw`.
#[derive(Clone)]
pub enum MappableCommand {
    Typable {
        name: String,
        args: String,
        doc: String,
    },
    Static {
        name: &'static str,
        fun: fn(cx: &mut Context),
        doc: &'static str,
    },
    Macro {
        name: String,
        keys: Vec<KeyEvent>,
    },
}

macro_rules! static_commands {
    ( $($name:ident, $doc:literal,)* ) => {
        $(
            #[allow(non_upper_case_globals)]
            pub const $name: Self = Self::Static {
                name: stringify!($name),
                fun: $name,
                doc: $doc
            };
        )*

        pub const STATIC_COMMAND_LIST: &'static [Self] = &[
            $( Self::$name, )*
        ];
    }
}

impl MappableCommand {
    pub fn execute(&self, cx: &mut Context) {
        match &self {
            Self::Typable { name, args, doc: _ } => {
                if let Some(command) = typed::TYPABLE_COMMAND_MAP.get(name.as_str()) {
                    // Set the register early so it can be seen by the typable command
                    cx.editor.selected_register = cx.register;
                    let mut cx = compositor::Context {
                        editor: cx.editor,
                        jobs: cx.jobs,
                        scroll: None,
                    };
                    let res = typed::command_prompt::execute_command(
                        &mut cx,
                        command,
                        args,
                        PromptEvent::Validate,
                    );
                    cx.editor.selected_register = None;
                    if let Err(e) = res {
                        cx.editor.set_error(format!("{}", e));
                    }
                } else {
                    cx.editor.set_error(format!("no such command: '{name}'"));
                }
            }
            Self::Static { fun, .. } => (fun)(cx),
            Self::Macro { keys, .. } => {
                // Protect against recursive macros.
                if cx.editor.macro_replaying.contains(&'@') {
                    cx.editor.set_error(
                        "Cannot execute macro because the [@] register is already playing a macro",
                    );
                    return;
                }
                cx.editor.macro_replaying.push('@');
                let keys = keys.clone();
                cx.callback.push(Box::new(move |compositor, cx| {
                    for key in keys.into_iter() {
                        compositor.handle_event(&compositor::Event::Key(key), cx);
                    }
                    cx.jobs.foreground.end_macro(cx.editor);
                }));
            }
        }
    }

    pub fn name(&self) -> &str {
        match &self {
            Self::Typable { name, .. } => name,
            Self::Static { name, .. } => name,
            Self::Macro { name, .. } => name,
        }
    }

    pub fn doc(&self) -> &str {
        match &self {
            Self::Typable { doc, .. } => doc,
            Self::Static { doc, .. } => doc,
            Self::Macro { name, .. } => name,
        }
    }

    #[rustfmt::skip]
    static_commands!(
        no_op, "Do nothing",
        move_char_left, "Move left",
        move_char_right, "Move right",
        move_line_up, "Move up",
        move_line_down, "Move down",
        move_visual_line_up, "Move up",
        move_visual_line_down, "Move down",
        extend_char_left, "Extend left",
        extend_char_right, "Extend right",
        extend_line_up, "Extend up",
        extend_line_down, "Extend down",
        extend_visual_line_up, "Extend up",
        extend_visual_line_down, "Extend down",
        copy_selection_on_next_line, "Add a cursor on the next line",
        copy_selection_on_prev_line, "Add a cursor on the previous line",
        move_next_word_start, "Move to start of next word",
        move_prev_word_start, "Move to start of previous word",
        move_next_word_end, "Move to end of next word",
        move_prev_word_end, "Move to end of previous word",
        move_next_long_word_start, "Move to start of next long word",
        move_prev_long_word_start, "Move to start of previous long word",
        move_next_long_word_end, "Move to end of next long word",
        move_prev_long_word_end, "Move to end of previous long word",
        move_next_sub_word_start, "Move to start of next sub word",
        move_prev_sub_word_start, "Move to start of previous sub word",
        move_next_sub_word_end, "Move to end of next sub word",
        move_prev_sub_word_end, "Move to end of previous sub word",
        move_parent_node_end, "Move to end of the parent node",
        move_parent_node_start, "Move to beginning of the parent node",
        extend_next_word_start, "Extend to start of next word",
        extend_prev_word_start, "Extend to start of previous word",
        extend_next_word_end, "Extend to end of next word",
        extend_prev_word_end, "Extend to end of previous word",
        extend_next_long_word_start, "Extend to start of next long word",
        extend_prev_long_word_start, "Extend to start of previous long word",
        extend_next_long_word_end, "Extend to end of next long word",
        extend_prev_long_word_end, "Extend to end of prev long word",
        extend_next_sub_word_start, "Extend to start of next sub word",
        extend_prev_sub_word_start, "Extend to start of previous sub word",
        extend_next_sub_word_end, "Extend to end of next sub word",
        extend_prev_sub_word_end, "Extend to end of prev sub word",
        extend_parent_node_end, "Extend to end of the parent node",
        extend_parent_node_start, "Extend to beginning of the parent node",
        find_till_char, "Select to just before the next given character",
        find_next_char, "Select to the next given character",
        extend_till_char, "Extend to just before the next given character",
        extend_next_char, "Extend to the next given character",
        till_prev_char, "Select back to just after the previous given character",
        find_prev_char, "Select back to the previous given character",
        extend_till_prev_char, "Extend back to just after the previous given character",
        extend_prev_char, "Extend back to the previous given character",
        repeat_last_motion, "Repeat the last `f`, `t`, `m`, `[` or `]` motion",
        replace, "Replace each selected character with a given one",
        switch_case, "Switch between uppercase and lowercase",
        switch_to_uppercase, "Switch to uppercase",
        switch_to_lowercase, "Switch to lowercase",
        page_up, "Move page up",
        page_down, "Move page down",
        half_page_up, "Move half page up",
        half_page_down, "Move half page down",
        page_cursor_up, "Move page and cursor up",
        page_cursor_down, "Move page and cursor down",
        page_cursor_half_up, "Move the cursor and page half a page up",
        page_cursor_half_down, "Move the cursor and page half a page down",
        select_all, "Select whole document",
        select_regex, "Select all regex matches inside selections",
        split_selection, "Split selections on regex matches",
        split_selection_on_newline, "Split selection on newlines",
        merge_selections, "Merge selections",
        merge_consecutive_selections, "Merge consecutive selections",
        search, "Search for regex pattern",
        rsearch, "Search backward for regex pattern",
        search_next, "Select next search match",
        search_prev, "Select previous search match",
        extend_search_next, "Add next search match to selection",
        extend_search_prev, "Add previous search match to selection",
        search_selection, "Search for the selection",
        search_selection_detect_word_boundaries, "Search for the selection, as a whole word if it is one",
        make_search_word_bounded, "Modify current search to make it word bounded",
        global_search, "Global search in workspace folder",
        extend_line, "Select current line, if already selected, extend to another line based on the anchor",
        move_lines_down, "Move the selected lines down",
        move_lines_up, "Move the selected lines up",
        extend_line_below, "Select the line, or extend to the next one",
        extend_line_above, "Select current line, if already selected, extend to previous line",
        select_line_above, "Select current line, if already selected, extend or shrink line above based on the anchor",
        select_line_below, "Select current line, if already selected, extend or shrink line below based on the anchor",
        extend_to_line_bounds, "Extend selection to whole lines",
        shrink_to_line_bounds, "Shrink selection to whole lines",
        delete_selection, "Delete selection",
        delete_selection_noyank, "Delete selection without yanking",
        change_selection, "Delete selection and enter insert mode",
        change_selection_noyank, "Delete selection and enter insert mode, without yanking",
        collapse_selection, "Reduce each selection to its cursor",
        flip_selections, "Swap the two ends of each selection",
        ensure_selections_forward, "Ensure all selections face forward",
        insert_mode, "Insert before selection",
        append_mode, "Append after selection",
        command_mode, "Type a `:` command",
        file_picker, "Open file picker",
        file_picker_in_current_buffer_directory, "Open file picker at current buffer's directory",
        file_picker_in_current_directory, "Open file picker at current working directory",
        file_tree, "Open, focus or close the file tree",
        file_explorer, "Open file explorer in workspace root",
        file_explorer_in_current_buffer_directory, "Open file explorer at current buffer's directory",
        file_explorer_in_current_directory, "Open file explorer at current working directory",
        code_action, "Show code actions",
        buffer_picker, "Open buffer picker",
        recent_file_picker, "Open recent file picker",
        jumplist_picker, "Open jumplist picker",
        symbol_picker, "Open symbol picker",
        syntax_symbol_picker, "Open symbol picker from syntax information",
        lsp_or_syntax_symbol_picker, "Open symbol picker from LSP or syntax information",
        changed_file_picker, "Open changed file picker",
        stage_changes, "Stage the changes on the selected lines",
        stage_file, "Stage the file",
        unstage_changes, "Unstage the changes on the selected lines",
        unstage_file, "Unstage the file",
        blame_line, "Show the commit of the line",
        compare_with_last_commit, "Compare with the last commit",
        file_history, "Compare with a commit from the history of the file",
        undo_change, "Undo the changes on the selected lines",
        keep_ours, "Keep our side of the conflict",
        keep_theirs, "Keep their side of the conflict",
        keep_both, "Keep both sides of the conflict",
        goto_next_conflict, "Goto next conflict",
        goto_prev_conflict, "Goto previous conflict",
        select_references_to_symbol_under_cursor, "Select all references to the symbol in this file",
        workspace_symbol_picker, "Open workspace symbol picker",
        syntax_workspace_symbol_picker, "Open workspace symbol picker from syntax information",
        lsp_or_syntax_workspace_symbol_picker, "Open workspace symbol picker from LSP or syntax information",
        diagnostics_picker, "Open diagnostic picker",
        workspace_diagnostics_picker, "Open workspace diagnostic picker",
        last_picker, "Open last picker",
        insert_at_line_start, "Insert at start of line",
        insert_at_line_end, "Insert at end of line",
        open_below, "Open new line below selection",
        open_above, "Open new line above selection",
        normal_mode, "Return to normal mode",
        select_mode, "Enter select mode",
        exit_select_mode, "Return to normal mode",
        goto_definition, "Go to definition",
        goto_declaration, "Go to declaration",
        add_newline_above, "Add newline above",
        add_newline_below, "Add newline below",
        goto_type_definition, "Go to type definition",
        goto_implementation, "Go to implementation",
        goto_file_start, "Go to line number N, or the start of the file",
        goto_file_end, "Go to file end",
        extend_to_file_start, "Extend to line number N, or the start of the file",
        extend_to_file_end, "Extend to file end",
        goto_file, "Go to files/URLs in selections",
        goto_file_hsplit, "Go to files in selections (hsplit)",
        goto_file_vsplit, "Go to files in selections (vsplit)",
        goto_reference, "Go to references",
        goto_window_top, "Go to the top of the screen",
        goto_window_center, "Go to the middle of the screen",
        goto_window_bottom, "Go to the bottom of the screen",
        goto_last_accessed_file, "Go to last accessed file",
        goto_last_modified_file, "Go to last modified file",
        goto_last_modification, "Go to the last change in this file",
        goto_line, "Go to line number N",
        goto_last_line, "Go to the last line",
        extend_to_last_line, "Extend to last line",
        goto_first_diag, "Go to first diagnostic",
        goto_last_diag, "Go to last diagnostic",
        goto_next_diag, "Go to next diagnostic",
        goto_prev_diag, "Go to previous diagnostic",
        goto_next_change, "Go to next change",
        goto_prev_change, "Go to previous change",
        goto_first_change, "Go to first change",
        goto_last_change, "Go to last change",
        goto_line_start, "Go to line start",
        goto_line_end, "Go to line end",
        goto_column, "Go to column number N, or the start of the line",
        extend_to_column, "Extend to column",
        goto_next_buffer, "Go to next buffer",
        goto_previous_buffer, "Go to previous buffer",
        goto_line_end_newline, "Go to newline at line end",
        goto_first_nonwhitespace, "Go to first non-blank in line",
        trim_selections, "Leave whitespace at the ends out of the selections",
        extend_to_line_start, "Extend to line start",
        extend_to_first_nonwhitespace, "Extend to first non-blank in line",
        extend_to_line_end, "Extend to line end",
        extend_to_line_end_newline, "Extend to line end",
        signature_help, "Show signature help",
        smart_tab, "Insert a tab in the indentation, or else go to the end of the syntax node",
        insert_tab, "Insert a tab or spaces",
        insert_newline, "Insert a line break",
        insert_char_interactive, "Insert an interactively-chosen char",
        append_char_interactive, "Append an interactively-chosen char",
        delete_char_backward, "Delete previous char",
        delete_char_forward, "Delete next char",
        delete_word_backward, "Delete previous word",
        delete_word_forward, "Delete next word",
        kill_to_line_start, "Delete till start of line",
        kill_to_line_end, "Delete till end of line",
        undo, "Undo change",
        redo, "Redo change",
        earlier, "Go back to an earlier state of the text",
        later, "Go forward to a later state of the text",
        commit_undo_checkpoint, "Start a new undo step",
        yank, "Yank selection",
        yank_to_clipboard, "Yank selections to clipboard",
        yank_to_primary_clipboard, "Yank selections to primary clipboard",
        yank_joined, "Join and yank selections",
        yank_joined_to_clipboard, "Join and yank selections to clipboard",
        yank_main_selection_to_clipboard, "Yank main selection to clipboard",
        yank_joined_to_primary_clipboard, "Join and yank selections to primary clipboard",
        yank_main_selection_to_primary_clipboard, "Yank main selection to primary clipboard",
        replace_with_yanked, "Replace selection with yanked text",
        replace_selections_with_clipboard, "Replace selections by clipboard content",
        replace_selections_with_primary_clipboard, "Replace selections by primary clipboard",
        paste_after, "Paste after selection",
        paste_before, "Paste before selection",
        paste_clipboard_after, "Paste clipboard after selections",
        paste_clipboard_before, "Paste clipboard before selections",
        paste_primary_clipboard_after, "Paste primary clipboard after selections",
        paste_primary_clipboard_before, "Paste primary clipboard before selections",
        indent, "Indent selection",
        unindent, "Unindent selection",
        format_selections, "Format selection",
        join_selections, "Join lines inside selection",
        join_selections_space, "Join lines inside selection and select spaces",
        keep_selections, "Keep selections matching regex",
        remove_selections, "Remove selections matching regex",
        align_selections, "Align the selections in a column",
        keep_primary_selection, "Keep only the primary selection",
        remove_primary_selection, "Remove primary selection",
        completion, "Invoke completion popup",
        hover, "Show documentation for the symbol under the cursor",
        toggle_comments, "Comment/uncomment selections",
        toggle_line_comments, "Line comment/uncomment selections",
        toggle_block_comments, "Block comment/uncomment selections",
        rotate_selections_forward, "Make the next selection the primary one",
        rotate_selections_backward, "Make the previous selection the primary one",
        rotate_selection_contents_forward, "Move the text of each selection to the next one",
        rotate_selection_contents_backward, "Move the text of each selection to the previous one",
        reverse_selection_contents, "Reverse selections contents",
        expand_selection, "Expand selection to parent syntax node",
        shrink_selection, "Shrink selection to previously expanded syntax node",
        select_next_sibling, "Select next sibling in the syntax tree",
        select_prev_sibling, "Select previous sibling in the syntax tree",
        select_all_siblings, "Select all siblings of the current node",
        select_all_children, "Select all children of the current node",
        jump_forward, "Go forward in the jumplist",
        jump_backward, "Go back in the jumplist",
        save_selection, "Save the position to the jumplist",
        jump_view_right, "Jump to right split",
        jump_view_left, "Jump to left split",
        jump_view_up, "Jump to split above",
        jump_view_down, "Jump to split below",
        swap_view_right, "Swap with right split",
        swap_view_left, "Swap with left split",
        swap_view_up, "Swap with split above",
        swap_view_down, "Swap with split below",
        transpose_view, "Switch between side by side and stacked",
        widen_view, "Make the split wider",
        narrow_view, "Make the split narrower",
        heighten_view, "Make the split higher",
        lower_view, "Make the split lower",
        equalize_views, "Make all splits the same size",
        rotate_view, "Go to next split",
        rotate_view_reverse, "Go to previous split",
        hsplit, "Split, with the new one below",
        hsplit_new, "New buffer in a split below",
        vsplit, "Split, with the new one on the right",
        vsplit_new, "New buffer in a split on the right",
        wclose, "Close split",
        wonly, "Close all other splits",
        select_register, "Choose a register for the next command",
        insert_register, "Insert the contents of a register",
        copy_between_registers, "Copy between two registers",
        align_view_middle, "Scroll sideways to center the cursor",
        align_view_top, "Scroll the line to the top",
        align_view_center, "Scroll the line to the middle",
        align_view_bottom, "Scroll the line to the bottom",
        scroll_up, "Scroll view up",
        scroll_down, "Scroll view down",
        toggle_fold, "Open the fold at the cursor or close the innermost one around it",
        fold_all, "Close all folds",
        open_all_folds, "Open all folds",
        match_brackets, "Go to matching bracket",
        surround_add, "Add a pair around the selection",
        surround_replace, "Replace the pair around the cursor",
        surround_delete, "Delete the pair around the cursor",
        select_textobject_around, "Select around a text object",
        select_textobject_inner, "Select inside a text object",
        goto_next_function, "Go to next function",
        goto_prev_function, "Go to previous function",
        goto_next_class, "Go to next type definition",
        goto_prev_class, "Go to previous type definition",
        goto_next_parameter, "Go to next parameter",
        goto_prev_parameter, "Go to previous parameter",
        goto_next_comment, "Go to next comment",
        goto_prev_comment, "Go to previous comment",
        goto_next_test, "Go to next test",
        goto_prev_test, "Go to previous test",
        goto_next_xml_element, "Go to next (X)HTML element",
        goto_prev_xml_element, "Go to previous (X)HTML element",
        goto_next_entry, "Go to next entry, such as an item of a list",
        goto_prev_entry, "Go to previous entry, such as an item of a list",
        goto_next_paragraph, "Go to next paragraph",
        goto_prev_paragraph, "Go to previous paragraph",
        dap_launch, "Launch debug target",
        dap_restart, "Restart debugging session",
        dap_toggle_breakpoint, "Toggle breakpoint",
        dap_continue, "Continue program execution",
        dap_pause, "Pause program execution",
        dap_step_in, "Step in",
        dap_step_out, "Step out",
        dap_next, "Step to next",
        dap_variables, "List variables",
        dap_terminate, "End debug session",
        dap_edit_condition, "Edit breakpoint condition on current line",
        dap_edit_log, "Edit breakpoint log message on current line",
        dap_switch_thread, "Switch current thread",
        dap_switch_stack_frame, "Switch stack frame",
        dap_enable_exceptions, "Enable exception breakpoints",
        dap_disable_exceptions, "Disable exception breakpoints",
        shell_pipe, "Replace each selection with the output of a shell command it is piped to",
        shell_pipe_to, "Pipe each selection to a shell command, ignoring the output",
        shell_insert_output, "Insert the output of a shell command before each selection",
        shell_append_output, "Append the output of a shell command after each selection",
        shell_keep_pipe, "Keep the selections for which a shell command succeeds",
        suspend, "Suspend Nelix and return to the shell",
        rename_symbol, "Rename symbol",
        increment, "Increase the number or date under the cursor",
        decrement, "Decrease the number or date under the cursor",
        record_macro, "Start or stop recording a macro",
        replay_macro, "Play a macro",
        command_palette, "Open command palette",
        settings_menu, "Open settings",
        goto_word, "Go to a word by its two-letter label",
        extend_to_word, "Extend to a word by its two-letter label",
        goto_next_tabstop, "Go to next snippet placeholder",
        goto_prev_tabstop, "Go to previous snippet placeholder",
        rotate_selections_first, "Make the first selection your primary one",
        rotate_selections_last, "Make the last selection your primary one",
    );
}

impl fmt::Debug for MappableCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MappableCommand::Static { name, .. } => {
                f.debug_tuple("MappableCommand").field(name).finish()
            }
            MappableCommand::Typable { name, args, .. } => f
                .debug_tuple("MappableCommand")
                .field(name)
                .field(args)
                .finish(),
            MappableCommand::Macro { name, keys, .. } => f
                .debug_tuple("MappableCommand")
                .field(name)
                .field(keys)
                .finish(),
        }
    }
}

impl fmt::Display for MappableCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for MappableCommand {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(suffix) = s.strip_prefix(':') {
            let (name, args, _) = command_line::split(suffix);
            ensure!(!name.is_empty(), "Expected typable command name");
            typed::TYPABLE_COMMAND_MAP
                .get(name)
                .map(|cmd| {
                    let doc = if args.is_empty() {
                        cmd.doc.to_string()
                    } else {
                        format!(":{} {:?}", cmd.name, args)
                    };
                    MappableCommand::Typable {
                        name: cmd.name.to_owned(),
                        doc,
                        args: args.to_string(),
                    }
                })
                .ok_or_else(|| anyhow!("No TypableCommand named '{}'", s))
        } else if let Some(suffix) = s.strip_prefix('@') {
            nelix_view::input::parse_macro(suffix).map(|keys| Self::Macro {
                name: s.to_string(),
                keys,
            })
        } else {
            MappableCommand::STATIC_COMMAND_LIST
                .iter()
                .find(|cmd| cmd.name() == s)
                .cloned()
                .ok_or_else(|| anyhow!("No command named '{}'", s))
        }
    }
}

impl<'de> Deserialize<'de> for MappableCommand {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(de::Error::custom)
    }
}

impl PartialEq for MappableCommand {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                MappableCommand::Typable {
                    name: first_name,
                    args: first_args,
                    ..
                },
                MappableCommand::Typable {
                    name: second_name,
                    args: second_args,
                    ..
                },
            ) => first_name == second_name && first_args == second_args,
            (
                MappableCommand::Static {
                    name: first_name, ..
                },
                MappableCommand::Static {
                    name: second_name, ..
                },
            ) => first_name == second_name,
            _ => false,
        }
    }
}

fn no_op(_cx: &mut Context) {}

/// The focused view and its document, to notice after waiting whether they are still the same.
fn focus(editor: &Editor) -> (ViewId, DocumentId) {
    let view = view!(editor);
    (view.id, view.doc)
}

pub fn completion(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let range = doc.selection(view.id).primary();
    let text = doc.text().slice(..);
    let cursor = range.cursor(text);

    cx.editor
        .handlers
        .trigger_completions(cursor, doc.id(), view.id);
}

fn suspend(_cx: &mut Context) {
    #[cfg(not(windows))]
    {
        // SAFETY: These are calls to standard POSIX functions.
        // Unsafe is necessary since we are calling outside of Rust.
        let is_session_leader = unsafe { libc::getpid() == libc::getsid(0) };

        // If nelix is the session leader, there is nothing to suspend to, so skip
        if is_session_leader {
            return;
        }
        // The shell should see what was written.
        let mut cx = compositor::Context {
            editor: _cx.editor,
            jobs: _cx.jobs,
            scroll: None,
        };
        let result = cx.after_writes(|_| {
            signal_hook::low_level::raise(signal_hook::consts::signal::SIGTSTP)?;
            Ok(())
        });
        if let Err(err) = result {
            cx.editor.set_error(err.to_string());
        }
    }
}
