use crate::{
    commands::{self, OnKeyCallback, OnKeyCallbackKind},
    compositor::{Component, Context, Event, EventResult},
    events::{OnModeSwitch, PostCommand},
    handlers::completion::CompletionItem,
    job, key,
    keymap::{KeymapResult, Keymaps},
    ui::{Completion, FileTreePanel, ProgressSpinners},
};

use nelix_core::{Position, unicode::width::UnicodeWidthStr};
use nelix_view::handlers::{file_tree::FileTreeEvent, open_files::OpenFilesEvent};
use nelix_view::{
    Editor, ViewId,
    document::Mode,
    editor::CompleteAction,
    graphics::{CursorKind, Modifier, Rect},
    input::KeyEvent,
    keyboard::{KeyCode, KeyModifiers},
    tree::Border,
};
use std::{mem::take, num::NonZeroUsize};

use tui::buffer::Buffer as Surface;

mod buffer_line;
mod comparing;
mod drawing;
mod highlights;
mod mouse;
mod repeating;

pub use repeating::InsertEvent;
use repeating::InsertRepeat;

pub struct EditorView {
    pub keymaps: Keymaps,
    on_next_key: Option<(OnKeyCallback, OnKeyCallbackKind)>,
    pseudo_pending: Vec<KeyEvent>,
    pub(crate) last_insert: (commands::MappableCommand, Vec<InsertEvent>),
    pub(crate) completion: Option<Completion>,
    /// Run once the completion menu is closed.
    pub(crate) after_completion: Vec<job::Callback>,
    spinners: ProgressSpinners,
    pub(crate) file_tree: FileTreePanel,
    /// The line between two splits that the mouse has hold of.
    dragged_border: Option<Border>,
    buffer_line: buffer_line::BufferLine,
    /// Tracks if the terminal window is focused by reaction to terminal focus events
    terminal_focused: bool,
}

impl EditorView {
    pub fn new(keymaps: Keymaps) -> Self {
        Self {
            keymaps,
            on_next_key: None,
            pseudo_pending: Vec::new(),
            last_insert: (commands::MappableCommand::normal_mode, Vec::new()),
            completion: None,
            after_completion: Vec::new(),
            spinners: ProgressSpinners::default(),
            file_tree: FileTreePanel::default(),
            dragged_border: None,
            buffer_line: Default::default(),
            terminal_focused: true,
        }
    }

    pub fn spinners_mut(&mut self) -> &mut ProgressSpinners {
        &mut self.spinners
    }

    /// Handle events by looking them up in `self.keymaps`. Returns None
    /// if event was handled (a command was executed or a subkeymap was
    /// activated). Only KeymapResult::{NotFound, Cancelled} is returned
    /// otherwise.
    fn handle_keymap_event(
        &mut self,
        mode: Mode,
        cxt: &mut commands::Context,
        event: KeyEvent,
    ) -> Option<KeymapResult> {
        self.pseudo_pending.extend(self.keymaps.pending());
        let key_result = self.keymaps.get(mode, event);
        cxt.editor.autoinfo = self.keymaps.sticky().map(|node| node.infobox());

        match key_result {
            KeymapResult::Matched(command) => self.run_commands(vec![command], mode, cxt),
            KeymapResult::MatchedSequence(commands) => self.run_commands(commands, mode, cxt),
            KeymapResult::Pending(node) => cxt.editor.autoinfo = Some(node.infobox()),
            KeymapResult::NotFound | KeymapResult::Cancelled(_) => return Some(key_result),
        }
        None
    }

    /// Runs the commands that a key is bound to. If one of them starts a program that the editor
    /// waits for, the rest follow once it is done.
    fn run_commands(
        &mut self,
        commands: Vec<commands::MappableCommand>,
        mut last_mode: Mode,
        cxt: &mut commands::Context,
    ) {
        let mut commands = commands.into_iter();
        while let Some(command) = commands.next() {
            command.execute(cxt);
            // The command closed the last view, there is nothing left to act on.
            if cxt.editor.should_close() {
                return;
            }
            nelix_event::dispatch(PostCommand {
                command: &command,
                cx: cxt,
            });

            let current_mode = cxt.editor.mode();
            if current_mode != last_mode {
                nelix_event::dispatch(OnModeSwitch {
                    old_mode: last_mode,
                    new_mode: current_mode,
                    cx: cxt,
                });

                // HAXX: if we just entered insert mode from normal, clear key buf
                // and record the command that got us into this mode.
                if current_mode == Mode::Insert {
                    // how we entered insert mode is important, and we should track that so
                    // we can repeat the side effect.
                    self.last_insert.0 = command;
                    self.last_insert.1.clear();
                }
            }

            last_mode = current_mode;

            // Commands like `:reload` or `:sh` need the file that `:write` before them writes in
            // the background.
            if let Some(commands::MappableCommand::Typable { .. }) = commands.as_slice().first()
                && cxt.jobs.is_writing(cxt.editor)
            {
                let rest = commands.collect();
                let rest = Self::continuation(cxt, move |view, cxt| {
                    view.run_commands(rest, last_mode, cxt)
                });
                cxt.jobs.foreground.after_writes(|compositor, cx| {
                    rest(compositor, cx);
                    Ok(())
                });
                return;
            }

            if cxt.jobs.foreground.is_running() && commands.len() > 0 {
                let rest = commands.collect();
                Self::defer(cxt, move |view, cxt| {
                    view.run_commands(rest, last_mode, cxt)
                });
                return;
            }
        }
    }

    /// Runs `rest`, the remainder of what a key does, once the current program is done.
    fn defer(
        cxt: &mut commands::Context,
        rest: impl FnOnce(&mut Self, &mut commands::Context) + 'static,
    ) {
        let rest = Self::continuation(cxt, rest);
        cxt.jobs.foreground.defer(rest);
    }

    /// Makes `rest`, the remainder of what a key does, callable outside of the key's handler.
    fn continuation<F>(
        cxt: &commands::Context,
        rest: F,
    ) -> impl FnOnce(&mut crate::compositor::Compositor, &mut Context) + use<F>
    where
        F: FnOnce(&mut Self, &mut commands::Context) + 'static,
    {
        let (count, register) = (cxt.count, cxt.register);
        move |compositor, cx| {
            let Some(view) = compositor.find::<Self>() else {
                return;
            };
            let mut cxt = commands::Context {
                editor: cx.editor,
                count,
                register,
                callback: Vec::new(),
                on_next_key_callback: None,
                jobs: cx.jobs,
            };
            rest(view, &mut cxt);
            if cxt.on_next_key_callback.is_some() {
                view.on_next_key = cxt.on_next_key_callback.take();
            }

            let callbacks = take(&mut cxt.callback);
            if cx.editor.should_close() {
                return;
            }
            Self::finish_edit(cx.editor);
            for callback in callbacks {
                callback(compositor, cx);
            }
        }
    }

    /// Scrolls to the cursor and commits an undo step, as after every key.
    pub(crate) fn finish_edit(editor: &mut Editor) {
        if editor.should_close() {
            return;
        }
        let config = editor.config();
        let mode = editor.mode();
        let (view, doc) = current!(editor);

        view.ensure_cursor_in_view(doc, config.scrolloff);

        // Store a history state if not in insert mode. This also takes care of
        // committing changes when leaving insert mode.
        if mode != Mode::Insert {
            doc.append_changes_to_history(view);
        }
    }

    fn insert_mode(&mut self, cx: &mut commands::Context, event: KeyEvent) {
        if let Some(keyresult) = self.handle_keymap_event(Mode::Insert, cx, event) {
            match keyresult {
                KeymapResult::NotFound => {
                    if !self.on_next_key(OnKeyCallbackKind::Fallback, cx, event)
                        && let Some(ch) = event.char()
                    {
                        commands::insert::insert_char(cx, ch)
                    }
                }
                KeymapResult::Cancelled(mut pending) => {
                    // The last key doesn't continue the sequence, but has a meaning of its own.
                    // An escape isn't part of `pending`. It only dismisses keys without text.
                    let last_key = if pending.last() != Some(&event) {
                        pending
                            .iter()
                            .any(|key| key.unmodified_char().is_some())
                            .then_some(event)
                    } else if pending.len() > 1 {
                        pending.pop()
                    } else {
                        None
                    };
                    for ch in pending.iter().filter_map(KeyEvent::unmodified_char) {
                        commands::insert::insert_char(cx, ch)
                    }
                    if let Some(key) = last_key {
                        self.insert_mode(cx, key);
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    fn command_mode(&mut self, mode: Mode, cxt: &mut commands::Context, event: KeyEvent) {
        match (event, cxt.editor.count) {
            // If the count is already started and the input is a number, always continue the count.
            (key!(i @ '0'..='9'), Some(count)) => {
                let i = i.to_digit(10).unwrap() as usize;
                let count = count.get() * 10 + i;
                if count > 100_000_000 {
                    return;
                }
                cxt.editor.count = NonZeroUsize::new(count);
            }
            // A non-zero digit will start the count if that number isn't used by a keymap.
            (key!(i @ '1'..='9'), None) if !self.keymaps.contains_key(mode, event) => {
                let i = i.to_digit(10).unwrap() as usize;
                cxt.editor.count = NonZeroUsize::new(i);
            }
            // special handling for repeat operator
            (key!('.'), _) if self.keymaps.pending().is_empty() => {
                let count = cxt.editor.count.map_or(1, NonZeroUsize::into);
                self.repeat_insert(
                    cxt,
                    InsertRepeat {
                        count,
                        ..InsertRepeat::default()
                    },
                );
                cxt.editor.count = None;
            }
            _ => {
                // set the count
                cxt.count = cxt.editor.count;

                // set the register
                cxt.register = cxt.editor.selected_register.take();

                let res = self.handle_keymap_event(mode, cxt, event);
                if matches!(&res, Some(KeymapResult::NotFound)) {
                    self.on_next_key(OnKeyCallbackKind::Fallback, cxt, event);
                }
                if self.keymaps.pending().is_empty() {
                    cxt.editor.count = None
                } else {
                    cxt.editor.selected_register = cxt.register.take();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_completion(
        &mut self,
        editor: &mut Editor,
        items: Vec<CompletionItem>,
        trigger_offset: usize,
        size: Rect,
    ) -> Option<Rect> {
        let mut completion = Completion::new(editor, items, trigger_offset);

        if completion.is_empty() {
            // skip if we got no completion results
            return None;
        }

        let area = completion.area(size, editor);
        editor.last_completion = Some(CompleteAction::Triggered);
        self.last_insert.1.push(InsertEvent::TriggerCompletion);

        self.completion = Some(completion);
        Some(area)
    }

    /// Lets the next key complete a command that was started outside of this view.
    pub(crate) fn set_on_next_key(&mut self, callback: Option<(OnKeyCallback, OnKeyCallbackKind)>) {
        self.on_next_key = callback;
    }

    pub fn clear_completion(&mut self, editor: &mut Editor) -> Option<OnKeyCallback> {
        self.completion = None;
        for callback in take(&mut self.after_completion) {
            tokio::spawn(job::dispatch_callback(callback));
        }
        let mut on_next_key: Option<OnKeyCallback> = None;
        editor.handlers.completions.request_controller.restart();
        editor.handlers.completions.active_completions.clear();
        if let Some(last_completion) = editor.last_completion.take() {
            match last_completion {
                CompleteAction::Triggered => (),
                CompleteAction::Applied {
                    trigger_offset,
                    changes,
                    placeholder,
                } => {
                    self.last_insert.1.push(InsertEvent::CompletionApply {
                        trigger_offset,
                        changes,
                    });
                    on_next_key = placeholder.then_some(Box::new(|cx, key| {
                        if let Some(c) = key.unmodified_char() {
                            let (view, doc) = current!(cx.editor);
                            if let Some(snippet) = &doc.active_snippet {
                                doc.apply(&snippet.delete_placeholder(doc.text()), view.id);
                            }
                            commands::insert::insert_char(cx, c);
                        }
                    }))
                }
                CompleteAction::Selected { savepoint } => {
                    let (view, doc) = current!(editor);
                    doc.restore(view, &savepoint, false);
                }
            }
        }
        on_next_key
    }

    fn focus_view(&mut self, editor: &mut Editor, view_id: ViewId) {
        // Clear the completion first: `focus` commits the old view's changes, which
        // invalidates the completion's savepoint.
        if editor.tree.focus != view_id {
            self.clear_completion(editor);
        }
        editor.focus(view_id);
    }

    pub fn handle_idle_timeout(&mut self, cx: &mut commands::Context) -> EventResult {
        commands::compute_inlay_hints_for_all_views(cx.editor, cx.jobs);

        EventResult::Ignored(None)
    }
}

/// Whether the focused doc's workspace is in restricted mode and running `trust` would
/// change something visible at the workspace level.
fn workspace_trust_indicator_visible(editor: &Editor) -> bool {
    let (_, doc) = nelix_view::current_ref!(editor);
    editor
        .workspace_trust
        .restricted_for_doc(doc.workspace_root(), doc.servers_to_load())
}

impl EditorView {
    /// must be called whenever the editor processed input that
    /// is not a `KeyEvent`. In these cases any pending keys/on next
    /// key callbacks must be canceled.
    fn handle_non_key_input(&mut self, cxt: &mut commands::Context) {
        cxt.editor.status_msg = None;
        cxt.editor.reset_idle_timer();
        // HACKS: create a fake key event that will never trigger any actual map
        // and therefore simply acts as "dismiss"
        let null_key_event = KeyEvent {
            code: KeyCode::Null,
            modifiers: KeyModifiers::empty(),
        };
        // dismiss any pending keys
        if let Some((on_next_key, _)) = self.on_next_key.take() {
            on_next_key(cxt, null_key_event);
        }
        self.handle_keymap_event(cxt.editor.mode, cxt, null_key_event);
        self.pseudo_pending.clear();
    }

    fn on_next_key(
        &mut self,
        kind: OnKeyCallbackKind,
        ctx: &mut commands::Context,
        event: KeyEvent,
    ) -> bool {
        if let Some((on_next_key, kind_)) = self.on_next_key.take() {
            if kind == kind_ {
                on_next_key(ctx, event);
                true
            } else {
                self.on_next_key = Some((on_next_key, kind_));
                false
            }
        } else {
            false
        }
    }
}

impl Component for EditorView {
    fn handle_event(
        &mut self,
        event: &Event,
        context: &mut crate::compositor::Context,
    ) -> EventResult {
        // A macro can close the last view and go on.
        if context.editor.should_close() {
            return EventResult::Ignored(None);
        }

        let mut cx = commands::Context {
            editor: context.editor,
            count: None,
            register: None,
            callback: Vec::new(),
            on_next_key_callback: None,
            jobs: context.jobs,
        };

        match event {
            Event::Paste(contents) => {
                self.handle_non_key_input(&mut cx);
                if self.file_tree.handle_paste(contents, cx.editor) {
                    return EventResult::Consumed(None);
                }
                cx.count = cx.editor.count;
                commands::yank::paste_bracketed_value(&mut cx, contents.clone());
                cx.editor.count = None;

                let config = cx.editor.config();
                let mode = cx.editor.mode();
                let (view, doc) = current!(cx.editor);
                view.ensure_cursor_in_view(doc, config.scrolloff);

                // Store a history state if not in insert mode. Otherwise wait till we exit insert
                // to include any edits to the paste in the history state.
                if mode != Mode::Insert {
                    doc.append_changes_to_history(view);
                }

                EventResult::Consumed(None)
            }
            Event::Resize(_width, _height) => {
                // Ignore this event, we handle resizing just before rendering to screen.
                // Handling it here but not re-rendering will cause flashing
                EventResult::Consumed(None)
            }
            &Event::Key(mut key) => {
                cx.editor.reset_idle_timer();
                canonicalize_key(&mut key);

                // clear status
                cx.editor.status_msg = None;

                let mode = cx.editor.mode();
                let is_new_sequence =
                    self.on_next_key.is_none() && self.keymaps.pending().is_empty();

                if is_new_sequence && self.file_tree.handle_key(key, &self.keymaps, &mut cx) {
                    cx.editor.autoinfo = self.file_tree.key_hints(cx.editor);
                } else if !self.on_next_key(OnKeyCallbackKind::PseudoPending, &mut cx, key) {
                    match mode {
                        Mode::Insert => {
                            // let completion swallow the event if necessary
                            let mut consumed = false;
                            if let Some(completion) = &mut self.completion {
                                let res = {
                                    // use a fake context here
                                    let mut cx = Context {
                                        editor: cx.editor,
                                        jobs: cx.jobs,
                                        scroll: None,
                                    };

                                    if let EventResult::Consumed(callback) =
                                        completion.handle_event(event, &mut cx)
                                    {
                                        consumed = true;
                                        Some(callback)
                                    } else if let EventResult::Consumed(callback) =
                                        completion.handle_event(&Event::Key(key!(Enter)), &mut cx)
                                    {
                                        Some(callback)
                                    } else {
                                        None
                                    }
                                };

                                if let Some(callback) = res
                                    && callback.is_some()
                                {
                                    // assume close_fn
                                    if let Some(cb) = self.clear_completion(cx.editor) {
                                        if consumed {
                                            cx.on_next_key_callback =
                                                Some((cb, OnKeyCallbackKind::Fallback))
                                        } else {
                                            self.on_next_key =
                                                Some((cb, OnKeyCallbackKind::Fallback));
                                        }
                                    }
                                }
                            }

                            // if completion didn't take the event, we pass it onto commands
                            if !consumed {
                                self.insert_mode(&mut cx, key);

                                // record last_insert key
                                self.last_insert.1.push(InsertEvent::Key(key));
                            }
                        }
                        mode => self.command_mode(mode, &mut cx, key),
                    }
                }

                self.on_next_key = cx.on_next_key_callback.take();
                match self.on_next_key {
                    Some((_, OnKeyCallbackKind::PseudoPending)) => self.pseudo_pending.push(key),
                    _ => self.pseudo_pending.clear(),
                }

                if self.file_tree.has_passed_keys() && self.keymaps.pending().is_empty() {
                    // Last, because the keys may have been meant for the tree after all.
                    let cancelled = key == key!(Esc);
                    cx.callback.push(Box::new(move |compositor, _| {
                        if let Some(view) = compositor.find::<Self>() {
                            view.file_tree.passed_keys_done(cancelled);
                        }
                    }));
                }

                // appease borrowck
                let callbacks = take(&mut cx.callback);

                // if the command consumed the last view, skip the render.
                // on the next loop cycle the Application will then terminate.
                if cx.editor.should_close() {
                    return EventResult::Ignored(None);
                }

                Self::finish_edit(cx.editor);
                let callback = if callbacks.is_empty() {
                    None
                } else {
                    let callback: crate::compositor::Callback = Box::new(move |compositor, cx| {
                        for callback in callbacks {
                            callback(compositor, cx)
                        }
                    });
                    Some(callback)
                };

                EventResult::Consumed(callback)
            }

            Event::Mouse(event) => self.handle_mouse_event(event, &mut cx),
            Event::IdleTimeout => self.handle_idle_timeout(&mut cx),
            Event::FocusGained => {
                self.terminal_focused = true;
                let open_files = &context.editor.handlers.open_files;
                let _ = open_files.send(OpenFilesEvent::FocusGained);
                let _ = context
                    .editor
                    .handlers
                    .file_tree
                    .send(FileTreeEvent::Refresh);
                EventResult::Consumed(None)
            }
            Event::FocusLost => {
                if context.editor.config().auto_save.focus_lost {
                    let options = commands::typed::writing::WriteAllOptions {
                        force: false,
                        automatic: true,
                        write_scratch: false,
                        auto_format: false,
                        code_actions: false,
                    };
                    if let Err(e) = commands::typed::writing::write_all_impl(context, options) {
                        context.editor.set_error(format!("{}", e));
                    }
                }
                self.terminal_focused = false;
                EventResult::Consumed(None)
            }
        }
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut Context) {
        // clear with background color
        surface.set_style(area, cx.editor.theme.get("ui.background"));
        let config = cx.editor.config();

        // check if bufferline should be rendered
        use nelix_view::editor::BufferLine;
        let use_bufferline = match config.bufferline {
            BufferLine::Always => true,
            BufferLine::Multiple if cx.editor.documents.len() > 1 => true,
            _ => false,
        };

        // -1 for commandline and -1 for bufferline
        let mut editor_area = area.clip_bottom(1);
        if use_bufferline {
            editor_area = editor_area.clip_top(1);
        }

        // if the terminal size suddenly changed, we need to trigger a resize
        cx.editor.resize(editor_area);
        cx.editor.update_comparison();

        if use_bufferline {
            self.buffer_line
                .render(cx.editor, area.with_height(1), surface);
        } else {
            self.buffer_line.hide();
        }

        for (view, is_focused) in cx.editor.tree.views() {
            let doc = cx.editor.document(view.doc).unwrap();
            let is_focused = is_focused && !self.file_tree.is_focused();
            self.render_view(cx.editor, doc, view, area, surface, is_focused);
        }
        self.file_tree.render(surface, cx.editor);

        if config.auto_info
            && let Some(mut info) = cx.editor.autoinfo.take()
        {
            info.render(area, surface, cx);
            cx.editor.autoinfo = Some(info)
        }

        let key_width = 15u16; // for showing pending keys
        let mut status_msg_width = 0;

        // render status msg
        if let Some(message) = cx.jobs.foreground.message() {
            status_msg_width = message.width();
            surface.set_stringn(
                area.x,
                area.y + area.height.saturating_sub(1),
                &message,
                area.width as usize,
                cx.editor.theme.get("ui.text"),
            );
        } else if let Some((status_msg, severity)) = &cx.editor.status_msg {
            status_msg_width = status_msg.width();
            use nelix_view::editor::Severity;
            let style = if *severity == Severity::Error {
                cx.editor.theme.get("error")
            } else {
                cx.editor.theme.get("ui.text")
            };

            surface.set_string(
                area.x,
                area.y + area.height.saturating_sub(1),
                status_msg,
                style,
            );
        }

        if area.width.saturating_sub(status_msg_width as u16) > key_width {
            let mut disp = String::new();
            if let Some(count) = cx.editor.count {
                disp.push_str(&count.to_string())
            }
            for key in self.keymaps.pending() {
                disp.push_str(&key.key_sequence_format());
            }
            for key in &self.pseudo_pending {
                disp.push_str(&key.key_sequence_format());
            }
            let style = cx.editor.theme.get("ui.text");
            let macro_width = if cx.editor.macro_recording.is_some() {
                3
            } else {
                0
            };
            let restricted = workspace_trust_indicator_visible(cx.editor);
            let trust_width = if restricted { 3 } else { 0 };
            surface.set_string(
                area.x
                    + area
                        .width
                        .saturating_sub(key_width + macro_width + trust_width),
                area.y + area.height.saturating_sub(1),
                disp.get(disp.len().saturating_sub(key_width as usize)..)
                    .unwrap_or(&disp),
                style,
            );
            if restricted {
                let style = style
                    .fg(nelix_view::graphics::Color::Yellow)
                    .add_modifier(Modifier::BOLD);
                surface.set_string(
                    area.x
                        .saturating_add(area.width.saturating_sub(3 + macro_width)),
                    area.y + area.height.saturating_sub(1),
                    "[⚠]",
                    style,
                );
            }
            if let Some((reg, _)) = cx.editor.macro_recording {
                let disp = format!("[{}]", reg);
                let style = style
                    .fg(nelix_view::graphics::Color::Yellow)
                    .add_modifier(Modifier::BOLD);
                surface.set_string(
                    area.x + area.width.saturating_sub(3),
                    area.y + area.height.saturating_sub(1),
                    &disp,
                    style,
                );
            }
        }

        if let Some(completion) = self.completion.as_mut() {
            completion.render(area, surface, cx);
        }
    }

    fn cursor(&self, _area: Rect, editor: &Editor) -> (Option<Position>, CursorKind) {
        if self.file_tree.is_focused() {
            return self.file_tree.cursor(editor);
        }
        match editor.cursor() {
            // all block cursors are drawn manually
            (pos, CursorKind::Block) => {
                if self.terminal_focused {
                    (pos, CursorKind::Hidden)
                } else {
                    // use terminal cursor when terminal loses focus
                    (pos, CursorKind::Underline)
                }
            }
            cursor => cursor,
        }
    }
}

fn canonicalize_key(key: &mut KeyEvent) {
    if let KeyEvent {
        code: KeyCode::Char(_),
        modifiers: _,
    } = key
    {
        key.modifiers.remove(KeyModifiers::SHIFT)
    }
}
