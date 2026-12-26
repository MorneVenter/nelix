//! The pickers for files, buffers, jumps, changes and commands.

use std::cell::RefCell;
use std::rc::Rc;

use nelix_core::Position;
use nelix_view::graphics::{CursorKind, Rect};
use tui::buffer::Buffer as Surface;

use super::*;
use crate::compositor::{Event, EventResult};

pub(super) fn file_picker(cx: &mut Context) {
    let root = find_workspace().0;
    if !root.exists() {
        cx.editor.set_error("Workspace directory does not exist");
        return;
    }
    let picker = ui::file_picker(cx.editor, root);
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn file_picker_in_current_buffer_directory(cx: &mut Context) {
    let doc_dir = doc!(cx.editor)
        .path()
        .and_then(|path| path.parent().map(|path| path.to_path_buf()));

    let path = match doc_dir {
        Some(path) => path,
        None => {
            let cwd = nelix_stdx::env::current_working_dir();
            if !cwd.exists() {
                cx.editor.set_error(
                    "Current buffer has no parent and current working directory does not exist",
                );
                return;
            }
            cx.editor.set_error(
                "Current buffer has no parent, opening file picker in current working directory",
            );
            cwd
        }
    };

    let picker = ui::file_picker(cx.editor, path);
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn file_picker_in_current_directory(cx: &mut Context) {
    let cwd = nelix_stdx::env::current_working_dir();
    if !cwd.exists() {
        cx.editor
            .set_error("Current working directory does not exist");
        return;
    }
    let picker = ui::file_picker(cx.editor, cwd);
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn file_explorer(cx: &mut Context) {
    let root = find_workspace().0;
    if !root.exists() {
        cx.editor.set_error("Workspace directory does not exist");
        return;
    }

    if let Ok(picker) = ui::file_explorer(root, cx.editor) {
        cx.push_layer(Box::new(overlaid(picker)));
    }
}

pub(super) fn file_explorer_in_current_buffer_directory(cx: &mut Context) {
    let doc_dir = doc!(cx.editor)
        .path()
        .and_then(|path| path.parent().map(|path| path.to_path_buf()));

    let path = match doc_dir {
        Some(path) => path,
        None => {
            let cwd = nelix_stdx::env::current_working_dir();
            if !cwd.exists() {
                cx.editor.set_error(
                    "Current buffer has no parent and current working directory does not exist",
                );
                return;
            }
            cx.editor.set_error(
                "Current buffer has no parent, opening file explorer in current working directory",
            );
            cwd
        }
    };

    if let Ok(picker) = ui::file_explorer(path, cx.editor) {
        cx.push_layer(Box::new(overlaid(picker)));
    }
}

pub(super) fn file_explorer_in_current_directory(cx: &mut Context) {
    let cwd = nelix_stdx::env::current_working_dir();
    if !cwd.exists() {
        cx.editor
            .set_error("Current working directory does not exist");
        return;
    }

    if let Ok(picker) = ui::file_explorer(cwd, cx.editor) {
        cx.push_layer(Box::new(overlaid(picker)));
    }
}

pub(super) struct PathStyleConfig {
    directory_style: Style,
    number_style: Style,
    colon_style: Style,
}

impl PathStyleConfig {
    pub(super) fn new(theme: &nelix_view::Theme) -> Self {
        Self {
            directory_style: theme.get("ui.text.directory"),
            number_style: theme.get("constant.numeric.integer"),
            colon_style: theme.get("punctuation"),
        }
    }

    pub(super) fn stylize<'a>(&self, path: Option<&'a Path>, line: Option<usize>) -> Cell<'a> {
        let mut spans = Vec::new();
        if let Some(path) = path {
            let directories = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| format!("{}{}", p.display(), std::path::MAIN_SEPARATOR))
                .unwrap_or_default();
            spans.push(Span::styled(directories, self.directory_style));
        }
        let filename = path.as_ref().map_or(SCRATCH_BUFFER_NAME.into(), |path| {
            path.file_name()
                .expect("all document names are normalized (can't end in `..`)")
                .to_string_lossy()
        });
        spans.push(Span::raw(filename));
        if let Some(line) = line {
            spans.extend([
                Span::styled(":", self.colon_style),
                Span::styled((line + 1).to_string(), self.number_style),
            ]);
        }

        Cell::from(Spans::from(spans))
    }
}

pub(super) fn buffer_picker(cx: &mut Context) {
    let current = view!(cx.editor).doc;

    struct BufferMeta<'a> {
        id: DocumentId,
        path: Option<Cow<'a, Path>>,
        is_modified: bool,
        is_current: bool,
        focused_at: std::time::Instant,
    }

    let new_meta = |doc: &Document| BufferMeta {
        id: doc.id(),
        path: doc
            .path()
            .map(ToOwned::to_owned)
            .map(nelix_stdx::path::get_relative_path),
        is_modified: doc.is_modified(),
        is_current: doc.id() == current,
        focused_at: doc.focused_at,
    };

    let mut items = cx
        .editor
        .documents
        .values()
        .map(new_meta)
        .collect::<Vec<BufferMeta>>();

    // mru
    items.sort_unstable_by_key(|item| std::cmp::Reverse(item.focused_at));

    let columns = [
        PickerColumn::new("id", |meta: &BufferMeta, _| meta.id.to_string().into()),
        PickerColumn::new("flags", |meta: &BufferMeta, _| {
            let mut flags = String::new();
            if meta.is_modified {
                flags.push('+');
            }
            if meta.is_current {
                flags.push('*');
            }
            flags.into()
        }),
        PickerColumn::new("path", |meta: &BufferMeta, config: &PathStyleConfig| {
            config.stylize(meta.path.as_deref(), None)
        }),
    ];

    let initial_cursor = if cx
        .editor
        .config()
        .buffer_picker
        .start_position
        .is_previous()
        && !items.is_empty()
    {
        1
    } else {
        0
    };

    let picker = Picker::new(
        columns,
        2,
        items,
        PathStyleConfig::new(&cx.editor.theme),
        |cx, meta, action| {
            cx.editor.switch(meta.id, action);
        },
    )
    .with_initial_cursor(initial_cursor)
    .with_preview(|editor, meta| {
        let doc = &editor.documents.get(&meta.id)?;
        let lines = doc.selections().values().next().map(|selection| {
            let cursor_line = selection.primary().cursor_line(doc.text().slice(..));
            ui::PreviewRange::Lines(cursor_line, cursor_line)
        });
        Some((meta.id.into(), lines))
    });
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn jumplist_picker(cx: &mut Context) {
    struct JumpMeta<'a> {
        id: DocumentId,
        path: Option<Cow<'a, Path>>,
        selection: Selection,
        line_start: usize,
        text: String,
        is_current: bool,
    }

    let new_meta = |view: &View, jump: &Jump| {
        let doc_id = jump.doc_id;
        let doc = doc!(cx.editor, &doc_id);
        let selection = jump.selection(doc);
        let text = doc.text().slice(..);
        let contents = selection
            .fragments(text)
            .map(Cow::into_owned)
            .collect::<Vec<_>>()
            .join(" ");
        let line_start = selection.primary().cursor_line(text);

        JumpMeta {
            id: doc_id,
            path: doc
                .path()
                .map(ToOwned::to_owned)
                .map(nelix_stdx::path::get_relative_path),
            selection,
            line_start,
            text: contents,
            is_current: view.doc == doc_id,
        }
    };

    let columns = [
        ui::PickerColumn::new("id", |item: &JumpMeta, _| item.id.to_string().into()),
        ui::PickerColumn::new("path", |item: &JumpMeta, config: &PathStyleConfig| {
            config.stylize(item.path.as_deref(), Some(item.line_start))
        }),
        ui::PickerColumn::new("flags", |item: &JumpMeta, _| {
            let mut flags = Vec::new();
            if item.is_current {
                flags.push("*");
            }

            if flags.is_empty() {
                "".into()
            } else {
                format!(" ({})", flags.join("")).into()
            }
        }),
        ui::PickerColumn::new("contents", |item: &JumpMeta, _| item.text.as_str().into()),
    ];

    let picker = Picker::new(
        columns,
        1, // path
        cx.editor
            .tree
            .views()
            .flat_map(|(view, _)| view.jumps.iter().rev().map(|jump| new_meta(view, jump))),
        PathStyleConfig::new(&cx.editor.theme),
        |cx, meta, action| {
            cx.editor.switch(meta.id, action);
            let config = cx.editor.config();
            let (view, doc) = (view_mut!(cx.editor), doc_mut!(cx.editor, &meta.id));
            doc.set_selection(view.id, meta.selection.clone());
            if action.align_view(view, doc.id()) {
                view.ensure_cursor_in_view_center(doc, config.scrolloff);
            }
        },
    )
    .with_preview(|editor, meta| {
        let doc = &editor.documents.get(&meta.id)?;
        let line = meta.selection.primary().cursor_line(doc.text().slice(..));
        Some((meta.id.into(), Some(ui::PreviewRange::Lines(line, line))))
    });
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn recent_file_picker(cx: &mut Context) {
    let Some(recent_files) = cx.editor.recent_files.clone() else {
        return;
    };
    struct RecentFile {
        path: PathBuf,
        relative_path: PathBuf,
    }
    let columns = [PickerColumn::new(
        "path",
        |file: &RecentFile, style: &PathStyleConfig| style.stylize(Some(&file.relative_path), None),
    )];
    let picker = Picker::new(
        columns,
        0,
        [],
        PathStyleConfig::new(&cx.editor.theme),
        |cx, RecentFile { path, .. }, action| {
            if let Err(err) = cx.editor.open(path, action) {
                cx.editor
                    .set_error(format!("Can't open {}: {err}", path.display()));
            }
        },
    )
    .with_preview(|_editor, file| Some((file.path.as_path().into(), None)));

    let injector = picker.injector();
    let current = doc!(cx.editor).path().map(Path::to_owned);
    let workspace = find_workspace().0;
    tokio::task::spawn_blocking(move || match recent_files.list(&workspace) {
        Ok(files) => {
            let files = files.into_iter().filter(|it| Some(it) != current.as_ref());
            for path in files.filter(|path| path.is_file()) {
                let relative_path = nelix_stdx::path::get_relative_path(&path).into_owned();
                let file = RecentFile {
                    path,
                    relative_path,
                };
                if injector.push(file).is_err() {
                    break;
                }
            }
        }
        Err(err) => status::report_blocking(
            anyhow::Error::new(err).context("Failed to read the recent files"),
        ),
    });
    cx.push_layer(Box::new(overlaid(picker)));
}

pub(super) fn changed_file_picker(cx: &mut Context) {
    pub struct FileChangeData {
        cwd: PathBuf,
        style_untracked: Style,
        style_modified: Style,
        style_conflict: Style,
        style_deleted: Style,
        style_renamed: Style,
    }

    let cwd = nelix_stdx::env::current_working_dir();
    if !cwd.exists() {
        cx.editor
            .set_error("Current working directory does not exist");
        return;
    }

    let added = cx.editor.theme.get("diff.plus");
    let modified = cx.editor.theme.get("diff.delta");
    let conflict = cx.editor.theme.get("diff.delta.conflict");
    let deleted = cx.editor.theme.get("diff.minus");
    let renamed = cx.editor.theme.get("diff.delta.moved");

    let columns = [
        PickerColumn::new("change", |change: &FileChange, data: &FileChangeData| {
            let (text, style) = match &change.kind {
                ChangeKind::New if change.is_staged => ("+ new", data.style_untracked),
                ChangeKind::New => ("+ untracked", data.style_untracked),
                ChangeKind::Modified => ("~ modified", data.style_modified),
                ChangeKind::Conflict => ("x conflict", data.style_conflict),
                ChangeKind::Deleted => ("- deleted", data.style_deleted),
                ChangeKind::Renamed { .. } => ("> renamed", data.style_renamed),
            };
            Span::styled(text, style).into()
        }),
        PickerColumn::new("staged", |change: &FileChange, _: &FileChangeData| {
            if change.is_staged { "✓ staged" } else { "" }.into()
        }),
        PickerColumn::new("path", |change: &FileChange, data: &FileChangeData| {
            let display_path = |path: &PathBuf| {
                path.strip_prefix(&data.cwd)
                    .unwrap_or(path)
                    .display()
                    .to_string()
            };
            let path = display_path(&change.path);
            match &change.kind {
                ChangeKind::Renamed { from } => format!("{} -> {path}", display_path(from)).into(),
                _ => path.into(),
            }
        }),
    ];

    let picker = Picker::new(
        columns,
        2, // path
        [],
        FileChangeData {
            cwd: cwd.clone(),
            style_untracked: added,
            style_modified: modified,
            style_conflict: conflict,
            style_deleted: deleted,
            style_renamed: renamed,
        },
        |cx, meta: &FileChange, action| {
            let path_to_open = &meta.path;
            if let Err(e) = cx.editor.open(path_to_open, action) {
                let err = if let Some(err) = e.source() {
                    format!("{}", err)
                } else {
                    format!("unable to open \"{}\"", path_to_open.display())
                };
                cx.editor.set_error(err);
            }
        },
    )
    .with_preview(|_editor, meta| Some((meta.path.as_path().into(), None)));
    let injector = picker.injector();

    let trust_full = cx
        .editor
        .workspace_trust
        .query(
            &nelix_loader::find_workspace_in(&cwd).0,
            nelix_loader::workspace_trust::TrustQuery::Git,
        )
        .is_trusted();
    cx.editor
        .diff_providers
        .clone()
        .for_each_changed_file(cwd, trust_full, move |change| match change {
            Ok(change) => injector.push(change).is_ok(),
            Err(err) => {
                status::report_blocking(err);
                true
            }
        });
    cx.push_layer(Box::new(overlaid(picker)));
}

/// Runs the command chosen in its picker once the picker is closed, so that the command can open
/// another picker or wait for a key like one bound to a key can.
struct CommandPalette<T> {
    picker: T,
    chosen: Rc<RefCell<Option<MappableCommand>>>,
    register: Option<char>,
    count: Option<NonZeroUsize>,
}

impl<T: Component> Component for CommandPalette<T> {
    fn handle_event(&mut self, event: &Event, cx: &mut compositor::Context) -> EventResult {
        let result = self.picker.handle_event(event, cx);
        let Some(command) = self.chosen.borrow_mut().take() else {
            return result;
        };
        let (EventResult::Consumed(close) | EventResult::Ignored(close)) = result;
        let (register, count) = (self.register, self.count);
        EventResult::Consumed(Some(Box::new(move |compositor, cx| {
            if let Some(close) = close {
                close(compositor, cx);
            }
            execute_from_palette(&command, register, count, compositor, cx);
        })))
    }

    fn render(&mut self, area: Rect, surface: &mut Surface, cx: &mut compositor::Context) {
        self.picker.render(area, surface, cx)
    }

    fn cursor(&self, area: Rect, editor: &Editor) -> (Option<Position>, CursorKind) {
        self.picker.cursor(area, editor)
    }

    fn required_size(&mut self, viewport: (u16, u16)) -> Option<(u16, u16)> {
        self.picker.required_size(viewport)
    }

    fn id(&self) -> Option<&'static str> {
        self.picker.id()
    }
}

fn execute_from_palette(
    command: &MappableCommand,
    register: Option<char>,
    count: Option<NonZeroUsize>,
    compositor: &mut Compositor,
    cx: &mut compositor::Context,
) {
    let mut ctx = Context {
        register,
        count,
        editor: cx.editor,
        callback: Vec::new(),
        on_next_key_callback: None,
        jobs: cx.jobs,
    };
    let focus = view!(ctx.editor).id;

    command.execute(&mut ctx);

    if ctx.editor.tree.contains(focus) {
        let config = ctx.editor.config();
        let mode = ctx.editor.mode();
        let view = view_mut!(ctx.editor, focus);
        let doc = doc_mut!(ctx.editor, &view.doc);

        view.ensure_cursor_in_view(doc, config.scrolloff);

        if mode != Mode::Insert {
            doc.append_changes_to_history(view);
        }
    }

    let on_next_key = ctx.on_next_key_callback.take();
    let callbacks = std::mem::take(&mut ctx.callback);
    if let Some(editor_view) = compositor.find::<ui::EditorView>() {
        editor_view.set_on_next_key(on_next_key);
    }
    for callback in callbacks {
        callback(compositor, cx);
    }
}

pub fn settings_menu(cx: &mut Context) {
    let settings = ui::settings::open(cx.editor);
    cx.push_layer(Box::new(settings));
}

pub fn command_palette(cx: &mut Context) {
    let register = cx.register;
    let count = cx.count;

    cx.callback.push(Box::new(
        move |compositor: &mut Compositor, cx: &mut compositor::Context| {
            let keymap = compositor.find::<ui::EditorView>().unwrap().keymaps.map()
                [&cx.editor.mode]
                .reverse_map();

            let commands = MappableCommand::STATIC_COMMAND_LIST.iter().cloned().chain(
                typed::TYPABLE_COMMAND_LIST
                    .iter()
                    .map(|cmd| MappableCommand::Typable {
                        name: cmd.name.to_owned(),
                        args: String::new(),
                        doc: cmd.doc.to_owned(),
                    }),
            );

            let columns = [
                ui::PickerColumn::new("name", |item, _| match item {
                    MappableCommand::Typable { name, .. } => format!(":{name}").into(),
                    MappableCommand::Static { name, .. } => (*name).into(),
                    MappableCommand::Macro { .. } => {
                        unreachable!("macros aren't included in the command palette")
                    }
                }),
                ui::PickerColumn::new(
                    "bindings",
                    |item: &MappableCommand, keymap: &crate::keymap::ReverseKeymap| {
                        keymap
                            .get(item.name())
                            .map(|bindings| {
                                bindings.iter().fold(String::new(), |mut acc, bind| {
                                    if !acc.is_empty() {
                                        acc.push(' ');
                                    }
                                    for key in bind {
                                        acc.push_str(&key.key_sequence_format());
                                    }
                                    acc
                                })
                            })
                            .unwrap_or_default()
                            .into()
                    },
                ),
                ui::PickerColumn::new("doc", |item: &MappableCommand, _| item.doc().into()),
            ];

            let chosen = Rc::new(RefCell::new(None));
            let picker = Picker::new(columns, 0, commands, keymap, {
                let chosen = chosen.clone();
                move |_cx, command, _action| {
                    chosen.borrow_mut().replace(command.clone());
                }
            });
            compositor.push(Box::new(CommandPalette {
                picker: overlaid(picker),
                chosen,
                register,
                count,
            }));
        },
    ));
}

pub(super) fn last_picker(cx: &mut Context) {
    cx.callback.push(Box::new(|compositor, cx| {
        if let Some(picker) = compositor.last_picker.take() {
            compositor.push(picker);
        } else {
            cx.editor.set_error("no last picker")
        }
    }));
}

pub(super) fn lsp_or_syntax_symbol_picker(cx: &mut Context) {
    let doc = doc!(cx.editor);

    if doc
        .language_servers_with_feature(LanguageServerFeature::DocumentSymbols)
        .next()
        .is_some()
    {
        lsp::symbol_picker(cx);
    } else if doc.syntax().is_some() {
        syntax_symbol_picker(cx);
    } else {
        cx.editor
            .set_error("No language server supporting document symbols or syntax info available");
    }
}

pub(super) fn lsp_or_syntax_workspace_symbol_picker(cx: &mut Context) {
    let doc = doc!(cx.editor);

    if doc
        .language_servers_with_feature(LanguageServerFeature::WorkspaceSymbols)
        .next()
        .is_some()
    {
        lsp::workspace_symbol_picker(cx);
    } else {
        syntax_workspace_symbol_picker(cx);
    }
}
