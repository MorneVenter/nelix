# Overview of the code

This describes how Nelix is built, for people who want to change it. Run
`cargo doc --open` for the documentation of the types and functions.

Roughly from the bottom up:

| Crate | What it does |
| --- | --- |
| `nelix-stdx` | Extends the standard library and `ropey`: paths, environment, text |
| `nelix-core` | Text, selections, changes and syntax, as functions without state |
| `nelix-event` | Events, and hooks that react to them |
| `nelix-loader` | Finds and edits config files, and builds grammars |
| `nelix-tools` | Installs language servers, linters and formatters |
| `nelix-lsp-types` | The types of the Language Server Protocol |
| `nelix-lsp` | Talks to language servers |
| `nelix-dap` | Talks to debuggers |
| `nelix-vcs` | Asks git what changed |
| `nelix-view` | The state of the editor: documents, splits and settings |
| `nelix-tui` | Draws to the terminal. It began as a copy of tui-rs |
| `nelix-term` | The program itself: commands, keys and everything you see |

## Core

The core contains basic building blocks used to construct the editor. It is
heavily based on [CodeMirror 6](https://codemirror.net/6/docs/). The primitives
are functional: most operations won't modify data in place but instead return
a new copy.

The main data structure used for representing buffers is a `Rope`. We re-export
the excellent [ropey](https://github.com/cessen/ropey) library. Ropes are cheap
to clone, and allow us to easily make snapshots of a text state.

Multiple selections are a core editing primitive. Document selections are
represented by a `Selection`. Each `Range` in the selection consists of a moving
`head` and an immovable `anchor`. A single cursor in the editor is simply
a selection with a single range, with the head and the anchor in the same
position.

Ropes are modified by constructing a `Transaction`. It represents
a single coherent change to the document and can be applied to the rope.
A transaction can be inverted to produce an undo. Selections and marks can be
mapped over a transaction to translate to a position in the new text state after
applying the transaction.

> NOTE: `Transaction::change`/`Transaction::change_by_selection` is the main
> interface used to generate text edits.

`Syntax` is the interface used to interact with tree-sitter ASTs for syntax
highlighting and other features.

`position.rs` converts between places in the text and columns and rows. There
are three kinds, and mixing them up is a common mistake:

- `coords_at_pos` and `pos_at_coords`: the line, and the column in characters.
- `column_at_pos` and `pos_at_column`: the column in terminal cells, for
  aligning text and measuring indentation. Soft wrap and virtual text don't
  count.
- `visual_offset_from_block`, `visual_offset_from_anchor` and
  `char_idx_at_visual_offset`: the position as laid out, with soft wrap and
  virtual text. `View` builds on these for positions on the screen.

`folding.rs` decides which lines can fold and keeps the closed folds of a view
(`ClosedFolds`). `TextAnnotations` carries them to everything that lays out text,
so positions on the screen allow for them without further work. Code that counts
lines itself, instead of laying out text, has to use `ClosedFolds::step_lines`
or `visible_distance`.

`side_by_side.rs` lines up two texts by their changes. It gives each a `Filler`: how many
blank rows go above and below which line. `TextAnnotations` carries that too. Blank rows
above the first line are the only rows that belong to no character before them, so code that
counts rows from the start of a text has to allow for
`TextAnnotations::rows_above_anchor`.

`conflicts.rs` finds merge conflicts by their markers, and `tidy.rs` has the cleanup before
saving, such as removing spaces at the end of lines.

## Config files and tools

`config.toml` and `languages.toml` are read leniently: `config_file/mistakes.rs`
in `nelix-loader` checks the values one by one, leaves out what is wrong and
returns the mistakes. Loading a config therefore never fails, and the caller has
to show the mistakes.

`ConfigFile` in the same crate changes single values and keeps everything else as
it was written. Use `config::saving::edit` in `nelix-term` for this. It makes the
change again if another program saved the file meanwhile, and keeps a trusted
workspace trusted.

`nelix-tools` installs the programs listed in `nelix-tools/tools.toml`, which
explains its own format. A `Store` is a folder with a package for each version of
a tool, and a `bin` folder of small scripts that start the current versions.
Downloads are unpacked next to it and moved in place once they are complete and
their checksums match. The crate knows nothing about the editor and blocks, so
`language_setup/install.rs` in `nelix-term` runs it on a thread of its own.

Find programs with `nelix_loader::tools::which`, not on `PATH` directly.
Otherwise the installed tools aren't found.

After changing `tools.toml`, run `cargo xtask tools-update <name>` for the
checksums and `cargo xtask tools-check <name>` to install the tool and try it. A
CI job does the latter for all tools and platforms every week.

## View

This crate has the state of the editor and everything that changes it. It doesn't
handle keys, but it isn't independent of the terminal either.

A `Document` ties together the `Rope`, `Selection`(s), `Syntax`, document
`History`, language server (etc.) into a comprehensive representation of an open
file. `document.rs` has the type and how a document is opened, and the modules in
`document/` do the rest: `history.rs` changes the text and undoes changes,
`saving.rs` writes the file, and `transcoding.rs` converts its encoding.

A `View` represents an open split in the UI. It holds the currently open
document ID and other related state. Views encapsulate the gutter, status line,
diagnostics, and the inner area where the code is displayed.

The `Tree` lays out the views. It can reserve columns on either side of them for
a sidebar (`Editor::set_sidebar`), which the file tree uses unless it floats. The sidebar is
below the buffer line and above the command line, draws in `Tree::sidebar_area`,
and gives way when the terminal is too narrow.

The file tree has three parts:

- `FileTree` (`nelix-view/src/file_tree.rs`) decides which rows there are and what
  is selected and marked. It never reads files, so it can be tested without them.
- `nelix-term/src/handlers/file_tree.rs` reads and watches the open folders and
  asks git for changes, all in the background, and passes on only what is new.
- `FileTreePanel` (`nelix-term/src/ui/file_tree.rs`) belongs to `EditorView`. It
  handles keys and the mouse, draws, and starts file operations.

> NOTE: Multiple views are able to display the same document, so the document
> contains selections for each view. To retrieve, `document.selection()` takes
> a `ViewId`.

Closed folds are stored for each view too (`document/folds.rs`). Setting a
selection opens the folds that hide a cursor or an end of a range, so a command
that moves the cursor doesn't have to.

Documents are parsed on a background thread (`document/parsing.rs`), so opening
and editing don't wait for tree-sitter. There are two ways to get the tree:

- `Document::syntax` waits until it matches the text. Use it in commands, where
  the result has to be right. It gives up a second after the edit and returns
  nothing, so a huge file can't freeze the editor.
- `Document::recent_syntax` waits a few milliseconds at most and then returns
  the last finished tree, with functions that map positions between that tree's
  text and the current one. Use it for drawing. The parser asks for a redraw
  when it is done.

If updating a tree fails, the text is parsed again from the start. If that takes
over three seconds, the document has no tree, and the first edit a minute later
tries again.

`FileOperation` (`file_operations.rs`) creates, copies, moves or deletes a file
or folder. An operation asks the language servers first, does its work on a
blocking thread, and then `Editor::file_operation_done` updates the open
documents and tells the servers. None of it runs on the main thread, except what
finishes at once. Use it for every change to files other than saving. It refuses
to replace anything unless it is told to with `Existing::Replace`, which needs the
user's consent. `run_operations` in `nelix-term/src/commands/files.rs` runs several
and reports which of them failed.

`FileWatcher` (`file_watcher.rs`) tells about changes that other programs make.
Subscribers name the folders they care about, and get the changes in batches once
things calm down. It is in `Handlers`, so any feature can subscribe. Some file
systems send no notifications, so don't rely on it alone for anything that must
not be missed.

`DiskFile` (`document/disk.rs`) remembers the contents of a document's file as the
editor last read or wrote them. Comparing with these tells an outside change from
a new timestamp or the editor's own save. A document shares it with the tasks that
save and check the file, which take turns. `nelix-term/src/handlers/open_files.rs`
runs the checks when the watcher reports something, when the terminal gains focus
and every few seconds, and `Editor::follow_disk` applies what they find.

`Info` is the autoinfo box that shows hints when awaiting another key with bindings
like `g` and `m`. It is attached to the viewport as a whole.

`Surface` is like a buffer to which widgets draw themselves to, and the
surface is then rendered on the screen on each cycle.

`Rect`s are areas (simply an x and y coordinate with the origin at the
screen top left and then a height and width) which are part of a
`Surface`. They can be used to limit the area to which a `Component` can
render. For example if we wrap a `Markdown` component in a `Popup`
(think the documentation popup with space+k), Markdown's render method
will get a Rect that is the exact size of the popup.

Widgets are called `Component`s internally, and you can see most of them
in `nelix-term/src/ui`. Some components like `Popup` and `Overlay` can take
other components as children.

`Layer`s are how multiple components are displayed, and is simply a
`Vec<Component>`. Layers are managed by the `Compositor`. On each top
level render call, the compositor renders each component in the order
they were pushed into the stack. This makes multiple components "layer"
on top of one another. Hence we get a file picker displayed over the
editor, etc.

The `Editor` holds the global state: all the open documents, a tree
representation of all the view splits, the configuration, and a registry of
language servers. Use it to open and close files.

`Editor::comparison` (`comparison.rs`) holds the side-by-side diff: two views, and the
changes between their texts. `Editor::update_comparison` runs before each frame. It finds
out which side was scrolled, folded or edited, and makes the other one follow. So commands
don't need to know about it. If one of the views is gone or shows something else, the
comparison ends. Old versions are normal documents without a path, but edits of them are
taken back (`document/fixed.rs`).

## Git

`nelix-vcs` reads a repository with `gix`: the last commit, what changed, blame and
history. It works without the `git` program. `DiffHandle` keeps the changes between the last
commit and the text of a document, and compares on a thread of its own.

Only staging changes a repository. It runs `git` (`git/program.rs`), so that filters and
hooks behave as they do elsewhere, and needs a trusted workspace, because a repository can
make `git` start other programs. `diff/partial.rs` decides what the staged text becomes:
it compares the last commit, the staged text and the buffer, and applies only the chosen
changes.

## LSP

`nelix-lsp` starts language servers and exchanges messages with them. A `Client` is
the connection to one server, and the `Registry` has all of them. What the answers
mean for the editor is decided in `nelix-term/src/commands/lsp.rs` and in the
handlers.

## Term

The `main` function sets up a new `Application` that runs the event loop.

`commands.rs` lists the static commands, the ones that keys are bound to. Most
of them are in a module for their topic, such as `commands/motion.rs`,
`commands/selections.rs` or `commands/pickers.rs`. The commands typed after `:`
are listed in `commands/typed/list.rs`, with the code in modules by topic beside
it.

`keymap.rs` links commands to key combinations.

Nothing may block the event loop, but what is typed after `|sort` has to act on
the sorted text. `Foreground` in `job/foreground.rs` runs such programs: the loop
goes on, input is held back until the program is done, and the user can stop it.
Commands like `:wq` use `Context::after_writes` to wait for saves in the same way.

A clipboard can also need a program. `Registers` writes it in the background, and
pasting reads it with `Foreground`. Other readers, such as prompts and searches,
use `Registers::read`, which blocks but gives up after two seconds.

### Settings menu

`ui/settings.rs` has the state of the menu and what each key does. `rows.rs`
builds the pages from `SETTINGS`, the keymap and the list of languages,
`controls.rs` has the form controls, which know nothing about settings, and
`value.rs` turns the value of a setting into a control and back. A new setting
appears in the menu without any code here.

`language_setup.rs` decides what switching a language on or off writes to
`languages.toml`, and `handlers/language_setup.rs` offers it when a file opens.

### Drawing

`Application` draws after handling an event that changed something, or when a
background task asks for it with `nelix_event::request_redraw`. The `Compositor`
draws its layers into a `Surface`, and `nelix-tui` compares that with the last
frame and sends only the cells that differ to the terminal.

`EditorView` handles input and draws the splits (`ui/editor/drawing.rs`).
`ui/document.rs` draws the text of one view: it lays out the lines with
`DocumentFormatter`, takes the style of each character from the syntax tree and
the overlays, and draws virtual text through `Decoration`s. Text left and right
of the window is skipped, which is what keeps very long lines
fast.

[performance.md](performance.md) has the speed targets and how to measure them.

## Event

The `nelix-event` crate defines primitives for defining and acting on events
within the editor. "Events" cover things like opening, changing and closing of
documents, starting and stopping of language servers and more.

`nelix-event` has tools for defining events and registering _hooks_ which run
any time an event is emitted. `nelix-event` also provides `AsyncHook` - a tool
for running cancellable tasks which run after events with _debouncing_.

See the `AsyncHook` type for more information. Events can be created within the
`events!` macro. Synchronous hooks can be created with `register_hook!`. And
editor-wide events can be sent to hooks with `nelix_event::dispatch`.
