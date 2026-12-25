# Settings

This page lists every setting in `config.toml`. You can change them all in the
[settings menu](./configuration.md#settings-menu) too, with `Space ,`. For where the
file is and how it works, see [Change settings](./configuration.md).

Each heading names the table that the settings under it belong to. In the first
one, `mouse` goes under `[editor]`:

```toml
[editor]
mouse = false
```

- [General](#editor-section)
- [Auto-save](#editorauto-save-section)
- [Brackets and quotes](#editorauto-pairs-section)
- [Clipboard](#editorclipboard-provider-section)
- [Completing words](#editorword-completion-section)
- [Cursor shape](#editorcursor-shape-section)
- [File explorer](#editorfile-explorer-section)
- [Finding files](#editorfile-picker-section)
- [Gutters](#editorgutters-section)
- [Indent guides](#editorindent-guides-section)
- [Language servers](#editorlsp-section)
- [List of open files](#editorbuffer-picker-section)
- [Problems in the text](#editorinline-diagnostics-section)
- [Search](#editorsearch-section)
- [Status line](#editorstatusline-section)
- [Tab key](#editorsmart-tab-section)
- [Whitespace](#editorwhitespace-section)
- [Workspace trust](#editorworkspace-trust-section)
- [Wrapping long lines](#editorsoft-wrap-section)

## General: `[editor]` {#editor-section}

{{#include ./generated/settings.md:editor}}

## Auto-save: `[editor.auto-save]` {#editorauto-save-section}

{{#include ./generated/settings.md:auto-save}}

`auto-save = true` under `[editor]` is short for turning on `focus-lost`. Files that
[another program changed](./outside-changes.md) are left alone.

## Brackets and quotes: `[editor.auto-pairs]` {#editorauto-pairs-section}

Nelix types the second half of these pairs for you: <code>() {} [] '' "" ``</code>. To
turn that off:

```toml
[editor]
auto-pairs = false
```

To use other pairs, list all that you want. Each half is one character.

```toml
[editor.auto-pairs]
'(' = ')'
'{' = '}'
'[' = ']'
'"' = '"'
'<' = '>'
```

A language can have its own pairs in [`languages.toml`](./languages.md). They are used
unless the setting here is `false`.

```toml
[[language]]
name = "rust"

[language.auto-pairs]
'(' = ')'
'{' = '}'
'[' = ']'
'"' = '"'
'|' = '|'
```

## Clipboard: `[editor.clipboard-provider]` {#editorclipboard-provider-section}

Nelix finds out by itself how to reach the system clipboard. `:show-clipboard-provider`
shows what it chose. If that is wrong, name another. For example, this one lets the
terminal do it, which also works over SSH if your terminal supports OSC 52:

```toml
[editor]
clipboard-provider = "termcode"
```

You can also use your own commands. `yank` gets the text on its standard input, and
`paste` writes it to its standard output. The two for the primary clipboard are
optional.

```toml
[editor.clipboard-provider.custom]
yank = { command = "my-copy" }
paste = { command = "my-paste", args = ["--no-newline"] }
yank-primary = { command = "my-copy", args = ["--primary"] }
paste-primary = { command = "my-paste", args = ["--primary"] }
```

## Completing words: `[editor.word-completion]` {#editorword-completion-section}

Completion also offers words from the files that are open.

{{#include ./generated/settings.md:word-completion}}

## Cursor shape: `[editor.cursor-shape]` {#editorcursor-shape-section}

{{#include ./generated/settings.md:cursor-shape}}

With several cursors, only the primary one has this shape. A terminal can show just
one, so Nelix draws the others as blocks.

## File explorer: `[editor.file-explorer]` {#editorfile-explorer-section}

These are for the list that `Space .` opens. The [file tree](./file-tree.md) doesn't
use them. The explorer leaves nothing out by default, and reads the same
[ignore files](#ignore-files) as the file picker when you turn that on.

{{#include ./generated/settings.md:file-explorer}}

## Finding files: `[editor.file-picker]` {#editorfile-picker-section}

These are for the lists of files and for searching in all files.

{{#include ./generated/settings.md:file-picker}}

### Ignore files

Besides `.gitignore`, Nelix reads files with the same format that git doesn't know
about:

- `.ignore` in the project or a folder above it. Other search tools read this too.
- `.nelix/ignore` in the project.
- `ignore` in your [config directory](./configuration.md#config-files), for all
  projects.

A line that starts with `!` brings files back:

```text
# Show these, although they are hidden
!.github/
!.gitignore
```

## Gutters: `[editor.gutters]` {#editorgutters-section}

The gutters are the columns to the left of the text.

{{#include ./generated/settings.md:gutters}}

To only choose which ones to show, use the short form:

```toml
[editor]
gutters = ["diagnostics", "spacer", "line-numbers", "spacer", "diff"]
```

## Indent guides: `[editor.indent-guides]` {#editorindent-guides-section}

{{#include ./generated/settings.md:indent-guides}}

```toml
[editor.indent-guides]
render = true
character = "╎" # Or "▏", "┆", "┊", "⸽"
skip-levels = 1
```

## Language servers: `[editor.lsp]` {#editorlsp-section}

{{#include ./generated/settings.md:lsp}}

## List of open files: `[editor.buffer-picker]` {#editorbuffer-picker-section}

{{#include ./generated/settings.md:buffer-picker}}

With `previous`, `Space b` and `Enter` switch between two files.

```toml
[editor.buffer-picker]
start-position = "previous"
```

## Problems in the text: `[editor.inline-diagnostics]` {#editorinline-diagnostics-section}

A language server's problems can show below the code they are about, or at the end of
the line:

```text
fn main() {
  let baz = 1;
  let foo = bar; a local variable with a similar name exists: baz
            └─ no such value in this scope
}
```

These settings are for the text below. `end-of-line-diagnostics` under
[`[editor]`](#editor-section) is for the end of the line, which has the worst problem
that isn't shown below.

{{#include ./generated/settings.md:inline-diagnostics}}

## Search: `[editor.search]` {#editorsearch-section}

{{#include ./generated/settings.md:search}}

## Status line: `[editor.statusline]` {#editorstatusline-section}

The status line has a left, a middle and a right part. Each is a list of
elements.

```toml
[editor.statusline]
left = ["mode", "spinner"]
center = ["file-name"]
right = ["diagnostics", "selections", "position", "file-type"]
separator = "│"
mode.normal = "NORMAL"
mode.insert = "INSERT"
mode.select = "SELECT"
```

{{#include ./generated/settings.md:statusline}}

These are the elements:

{{#include ./generated/settings.md:statusline-elements}}

## Tab key: `[editor.smart-tab]` {#editorsmart-tab-section}

In insert mode, `Tab` indents at the start of a line, and elsewhere goes to the end of
[the part of the code](./editing.md#the-syntax-tree) you are in.

{{#include ./generated/settings.md:smart-tab}}

If you like this, you can use `Tab` and `Shift-Tab` for it in all modes. Some
terminals don't tell `Tab` and `Ctrl-i` apart, or don't know `Shift-Tab`.

```toml
[keys.normal]
tab = "move_parent_node_end"
S-tab = "move_parent_node_start"

[keys.insert]
S-tab = "move_parent_node_start"

[keys.select]
tab = "extend_parent_node_end"
S-tab = "extend_parent_node_start"
```

## Whitespace: `[editor.whitespace]` {#editorwhitespace-section}

Shows spaces, tabs and line endings as characters. To see them for a moment, run
`:set whitespace.render all`.

{{#include ./generated/settings.md:whitespace}}

```toml
[editor.whitespace.render]
default = "none" # For the kinds that aren't in this list
tab = "all"
nbsp = "all"

[editor.whitespace.characters]
tab = "→"
tabpad = "·"
```

## Workspace trust: `[editor.workspace-trust]` {#editorworkspace-trust-section}

Read [Workspace trust](./workspace-trust.md) before you change these.

{{#include ./generated/settings.md:workspace-trust}}

## Wrapping long lines: `[editor.soft-wrap]` {#editorsoft-wrap-section}

{{#include ./generated/settings.md:soft-wrap}}

```toml
[editor.soft-wrap]
enable = true
max-wrap = 25
wrap-indicator = "" # Shows nothing
```
