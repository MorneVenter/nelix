<!-- ANCHOR: editor -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `scrolloff` | Number of lines of padding around the edge of the screen when scrolling | 0 or more | `5` |
| `mouse` | Enable mouse mode | `true`, `false` | `true` |
| `mouse-yank-register` | Which register to use for mouse yanks | A single character | `"*"` |
| `middle-click-paste` | Copy text selected with the mouse, and paste it with a middle click | `true`, `false` | `true` |
| `default-yank-register` | Default register used for yank/paste | A single character | `'"'` |
| `scroll-lines` | Number of lines to scroll per scroll wheel step. The sign makes no difference | A whole number | `3` |
| `shell` | Shell to use when running external commands | A list of text values | `["sh", "-c"]`, or `["cmd", "/C"]` on Windows |
| `terminal` | Command that opens a terminal for a program being debugged, if the debug adapter asks for one. The program and its arguments are added after `args` | A table such as `{ command = "tmux", args = ["split-window"] }` | A new pane inside tmux or WezTerm, a new window on Windows, and otherwise unset |
| `line-number` | Line number display | `absolute`: each line's number<br>`relative`: the distance from the current line. When unfocused or in insert mode, line numbers are still absolute | `"absolute"` |
| `cursorline` | Highlight all lines with a cursor | `true`, `false` | `false` |
| `cursorcolumn` | Highlight all columns with a cursor | `true`, `false` | `false` |
| `continue-comments` | Whether to automatically add a line comment token when you create a new line inside a comment | `true`, `false` | `true` |
| `auto-pairs` | Automatically insert the closing half of a pair such as parentheses, brackets and quotes. A table replaces the default pairs | `true`, `false`<br>or a table such as `{ '(' = ')', '{' = '}' }` | `true` |
| `auto-completion` | Enable automatic pop up of auto-completion | `true`, `false` | `true` |
| `path-completion` | Enable filepath completion. Show files and directories if an existing path at the cursor was recognized, either absolute or relative to the current opened document or current working directory (if the buffer is not yet saved) | `true`, `false` | `true` |
| `auto-format` | Enable automatic formatting on save. In most cases, you also need to enable the `auto-format` setting under `languages.toml` | `true`, `false` | `true` |
| `idle-timeout` | Time in milliseconds since last keypress before idle timers trigger | 0 or more | `250` |
| `completion-timeout` | Time in milliseconds after typing a word character before completions are shown, set to 5 for instant | 0 or more | `250` |
| `preview-completion-insert` | Whether to apply completion item instantly when selected | `true`, `false` | `true` |
| `completion-trigger-len` | The min-length of word under cursor to trigger autocompletion | 0 to 255 | `2` |
| `completion-replace` | Whether to make completions always replace the entire word and not just the part before the cursor | `true`, `false` | `false` |
| `auto-info` | Whether to display info boxes | `true`, `false` | `true` |
| `true-color` | Whether to override automatic detection of terminal truecolor support in the event of a false negative | `true`, `false` | `false` |
| `undercurl` | Whether to override automatic detection of terminal undercurl support in the event of a false negative | `true`, `false` | `false` |
| `rulers` | List of column positions at which to display the rulers. Can be overridden by language specific `rulers` in `languages.toml` file | A list of numbers, each 0 to 65535 | `[]` |
| `bufferline` | Renders a line at the top of the editor displaying open buffers | `never`<br>`always`<br>`multiple`: only if more than one buffer is in use | `"never"` |
| `color-modes` | Whether to color the mode indicator with different colors depending on the mode itself | `true`, `false` | `false` |
| `text-width` | Maximum line length. Used for the `:reflow` command and soft-wrapping if `soft-wrap.wrap-at-text-width` is set | 0 or more | `80` |
| `workspace-lsp-roots` | Directories relative to the workspace root that are treated as LSP roots. Should only be set in `.nelix/config.toml` | A list of text values | `[]` |
| `default-line-ending` | The line ending to use for new documents | `native`: the platform's native line ending (`crlf` on Windows, otherwise `lf`)<br>`lf`<br>`crlf`<br>`ff`: only in builds with the `unicode-lines` feature<br>`cr`: only in builds with the `unicode-lines` feature<br>`nel`: only in builds with the `unicode-lines` feature | `"native"` |
| `insert-final-newline` | Whether to automatically insert a trailing line-ending on write if missing | `true`, `false` | `true` |
| `atomic-save` | Whether to use atomic operations to write documents to disk. This prevents data loss if the editor is interrupted while writing the file, but may confuse some file watching/hot reloading programs. Files of other users and files in temporary directories are always written in place | `true`, `false` | `true` |
| `trim-final-newlines` | Whether to automatically remove line-endings after the final one on write | `true`, `false` | `false` |
| `trim-trailing-whitespace` | Whether to automatically remove whitespace preceding line endings on write | `true`, `false` | `false` |
| `popup-border` | Which floating windows to draw a border around | `none`, `all`, `popup`, `menu` | `"none"` |
| `indent-heuristic` | How the indentation for a newly inserted line is computed. If the chosen heuristic is not available, a different one will be used as a fallback (the fallback order being `hybrid` -> `tree-sitter` -> `simple`) | `simple`: copies the indentation level from the previous line<br>`tree-sitter`: computes the indentation based on the syntax tree<br>`hybrid`: combines both approaches | `"hybrid"` |
| `jump-label-alphabet` | The characters that are used to generate two character jump labels. Characters at the start of the alphabet are used first. Each may appear only once | Text | `"abcdefghijklmnopqrstuvwxyz"` |
| `end-of-line-diagnostics` | Minimum severity of diagnostics to render at the end of the line. Set to `disable` to disable entirely. Refer to the settings of `inline-diagnostics` for more details | `disable`, `hint`, `info`, `warning`, `error` | `"hint"` |
| `clipboard-provider` | Which API to use for clipboard interaction, or a custom command set | `pasteboard`: macOS<br>`wayland`<br>`x-clip`<br>`x-sel`<br>`win32-yank`<br>`tmux`<br>`windows`: only on Windows<br>`termux`<br>`termcode`: the terminal, through OSC 52 codes<br>`none`<br>or a table as shown below | Platform and environment specific |
| `editor-config` | Whether to read settings from [EditorConfig](https://editorconfig.org) files | `true`, `false` | `true` |
| `rainbow-brackets` | Whether to render rainbow colors for matching brackets. Requires tree-sitter `rainbows.scm` queries for the language | `true`, `false` | `false` |
| `kitty-keyboard-protocol` | Whether to enable Kitty Keyboard Protocol | `auto`: if the terminal supports it<br>`enabled`<br>`disabled` | `"auto"` |
<!-- ANCHOR_END: editor -->

<!-- ANCHOR: statusline -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `left` | A list of elements aligned to the left of the statusline | A list of the elements below | `["mode", "spinner", "file-name", "read-only-indicator", "file-modification-indicator"]` |
| `center` | A list of elements aligned to the middle of the statusline | A list of the elements below | `[]` |
| `right` | A list of elements aligned to the right of the statusline | A list of the elements below | `["diagnostics", "selections", "register", "position", "file-encoding"]` |
| `separator` | The text shown by the `separator` element | Text | `"│"` |
| `mode.normal` | The text shown in the `mode` element for normal mode | Text | `"NOR"` |
| `mode.insert` | The text shown in the `mode` element for insert mode | Text | `"INS"` |
| `mode.select` | The text shown in the `mode` element for select mode | Text | `"SEL"` |
| `diagnostics` | A list of severities which are displayed for the current buffer | A list of:<br>`hint`, `info`, `warning`, `error` | `["warning", "error"]` |
| `workspace-diagnostics` | A list of severities which are displayed for the workspace | A list of:<br>`hint`, `info`, `warning`, `error` | `["warning", "error"]` |
<!-- ANCHOR_END: statusline -->

<!-- ANCHOR: lsp -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Enables LSP integration. Setting to false will completely disable language servers regardless of language settings | `true`, `false` | `true` |
| `offer-setup` | Offer to install the tools for a language when one of its files is opened for the first time | `true`, `false` | `true` |
| `display-messages` | Display LSP `window/showMessage` messages below statusline | `true`, `false` | `true` |
| `display-progress-messages` | Display LSP progress messages below statusline. By default, only a progress spinner is shown in the statusline, beside the file path | `true`, `false` | `false` |
| `auto-signature-help` | Enable automatic popup of signature help (parameter hints) | `true`, `false` | `true` |
| `auto-document-highlight` | Automatically highlight symbol references at the cursor | `true`, `false` | `false` |
| `display-inlay-hints` | Display inlay hints. You may also have to activate them in the language server config for them to appear, not just in Nelix | `true`, `false` | `false` |
| `inlay-hints-length-limit` | Maximum displayed length of inlay hints, not counting the `…` that is added when one is cut off. If unset, there is no limit | 1 to 255 | Unset |
| `display-color-swatches` | Show color swatches next to colors | `true`, `false` | `true` |
| `display-signature-help-docs` | Display docs under signature help popup | `true`, `false` | `true` |
| `snippets` | Enables snippet completions. Requires a server restart (`:lsp-restart`) to take effect after `:config-reload`/`:set` | `true`, `false` | `true` |
| `goto-reference-include-declaration` | Include declaration in the goto references popup | `true`, `false` | `true` |
<!-- ANCHOR_END: lsp -->

<!-- ANCHOR: cursor-shape -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `normal` | Cursor shape in normal mode | `block`, `bar`, `underline`, `hidden` | `"block"` |
| `insert` | Cursor shape in insert mode | `block`, `bar`, `underline`, `hidden` | `"block"` |
| `select` | Cursor shape in select mode | `block`, `bar`, `underline`, `hidden` | `"block"` |
<!-- ANCHOR_END: cursor-shape -->

<!-- ANCHOR: file-picker -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `hidden` | Enables ignoring hidden files | `true`, `false` | `true` |
| `follow-symlinks` | Follow symlinks instead of ignoring them | `true`, `false` | `true` |
| `deduplicate-links` | Ignore symlinks that point at files already shown in the picker | `true`, `false` | `true` |
| `parents` | Enables reading ignore files from parent directories | `true`, `false` | `true` |
| `ignore` | Enables reading `.ignore` files | `true`, `false` | `true` |
| `git-ignore` | Enables reading `.gitignore` files | `true`, `false` | `true` |
| `git-global` | Enables reading global `.gitignore`, whose path is specified in git's config: `core.excludesfile` option | `true`, `false` | `true` |
| `git-exclude` | Enables reading `.git/info/exclude` files | `true`, `false` | `true` |
| `max-depth` | Maximum depth to recurse. If unset, there is no limit | 0 or more | Unset |
<!-- ANCHOR_END: file-picker -->

<!-- ANCHOR: file-explorer -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `hidden` | Enables ignoring hidden files | `true`, `false` | `false` |
| `follow-symlinks` | Follow symlinks instead of ignoring them | `true`, `false` | `false` |
| `parents` | Enables reading ignore files from parent directories | `true`, `false` | `false` |
| `ignore` | Enables reading `.ignore` files | `true`, `false` | `false` |
| `git-ignore` | Enables reading `.gitignore` files | `true`, `false` | `false` |
| `git-global` | Enables reading global `.gitignore`, whose path is specified in git's config: `core.excludesfile` option | `true`, `false` | `false` |
| `git-exclude` | Enables reading `.git/info/exclude` files | `true`, `false` | `false` |
| `flatten-dirs` | Enables flattening single child directories | `true`, `false` | `true` |
<!-- ANCHOR_END: file-explorer -->

<!-- ANCHOR: buffer-picker -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `start-position` | Controls behavior for which buffer is initially selected | `current`: the current buffer<br>`previous`: the buffer used before it | `"current"` |
<!-- ANCHOR_END: buffer-picker -->

<!-- ANCHOR: auto-save -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `focus-lost` | Enable automatic saving on the focus moving away from Nelix. Requires focus event support from your terminal | `true`, `false` | `false` |
| `after-delay.enable` | Enable automatic saving after `auto-save.after-delay.timeout` milliseconds have passed since last edit | `true`, `false` | `false` |
| `after-delay.timeout` | Time in milliseconds since last edit before auto save timer triggers | 0 or more | `3000` |
<!-- ANCHOR_END: auto-save -->

<!-- ANCHOR: search -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `smart-case` | Enable smart case regex searching (case-insensitive unless pattern contains upper case characters) | `true`, `false` | `true` |
| `wrap-around` | Whether the search should wrap after depleting the matches | `true`, `false` | `true` |
<!-- ANCHOR_END: search -->

<!-- ANCHOR: whitespace -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `render` | Whether to render whitespace. A table sets each kind of whitespace separately, and `default` applies to the kinds that are left out | `none`, `all`<br>or a table such as `{ default = "none", space = "all", nbsp = "all", nnbsp = "all", tab = "all", newline = "none" }` | `"none"` |
| `characters.space` | Character to show for a space | A single character | `"·"` |
| `characters.nbsp` | Character to show for a non-breaking space | A single character | `"⍽"` |
| `characters.nnbsp` | Character to show for a narrow non-breaking space | A single character | `"␣"` |
| `characters.tab` | Character to show at the start of a tab | A single character | `"→"` |
| `characters.tabpad` | Character that fills the rest of the width of a tab | A single character | `" "` |
| `characters.newline` | Character to show for a line ending | A single character | `"⏎"` |
<!-- ANCHOR_END: whitespace -->

<!-- ANCHOR: indent-guides -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `render` | Whether to render indent guides | `true`, `false` | `false` |
| `character` | Literal character to use for rendering the indent guide | A single character | `"│"` |
| `skip-levels` | Number of indent levels to skip | 0 to 255 | `0` |
<!-- ANCHOR_END: indent-guides -->

<!-- ANCHOR: gutters -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `layout` | The gutters to display, from left to right. Use `spacer` for space between them and before the text | A list of:<br>`diagnostics`: marks for diagnostics and other features such as breakpoints<br>`line-numbers`: line numbers<br>`spacer`: an empty column<br>`diff`: changes since the last commit<br>`code-action-hint`: a mark where a code action is available<br>`folds`: marks for lines that can fold, which can be clicked | `["diagnostics", "spacer", "line-numbers", "folds", "diff"]` |
| `line-numbers.min-width` | The minimum number of characters to use for line numbers | 0 or more | `3` |
<!-- ANCHOR_END: gutters -->

<!-- ANCHOR: soft-wrap -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Whether soft wrapping is enabled | `true`, `false` | `false` |
| `max-wrap` | Maximum free space left at the end of the line. Never more than a quarter of the width of the view | 0 to 65535 | `20` |
| `max-indent-retain` | Maximum indentation to carry over when soft wrapping a line. Never more than two fifths of the width of the view | 0 to 65535 | `40` |
| `wrap-indicator` | Text inserted before soft wrapped lines, highlighted with `ui.virtual.wrap` | Text | `"↪ "` |
| `wrap-at-text-width` | Soft wrap at `text-width` instead of using the full viewport size | `true`, `false` | `false` |
<!-- ANCHOR_END: soft-wrap -->

<!-- ANCHOR: smart-tab -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | If set to true, then when the cursor is in a position with non-whitespace to its left, instead of inserting a tab, it will run `move_parent_node_end`. If there is only whitespace to the left, then it inserts a tab as normal. With the default bindings, to explicitly insert a tab character, press Shift-tab | `true`, `false` | `true` |
| `supersede-menu` | Normally, when a menu is on screen, such as when auto complete is triggered, the tab key is bound to cycling through the items. This means when menus are on screen, one cannot use the tab key to trigger the `smart-tab` command. If this option is set to true, the `smart-tab` command always takes precedence, which means one cannot use the tab key to cycle through menu items. One of the other bindings must be used instead, such as arrow keys or `C-n`/`C-p` | `true`, `false` | `false` |
<!-- ANCHOR_END: smart-tab -->

<!-- ANCHOR: inline-diagnostics -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `cursor-line` | The minimum severity that a diagnostic must have to be shown inline on the line that contains the primary cursor. Set to `disable` to not show any diagnostics inline. This option does not have any effect when in insert-mode and will only take effect 350ms after moving the cursor to a different line | `disable`, `hint`, `info`, `warning`, `error` | `"warning"` |
| `other-lines` | The minimum severity that a diagnostic must have to be shown inline on a line that does not contain the cursor-line. Set to `disable` to not show any diagnostics inline | `disable`, `hint`, `info`, `warning`, `error` | `"disable"` |
| `min-diagnostic-width` | The minimum width to keep for the diagnostic text. No diagnostics are shown inline if the view is narrower than this and the prefix | 0 to 65535 | `40` |
| `prefix-len` | How many horizontal bars `─` are rendered before the diagnostic text | 0 to 65535 | `1` |
| `max-wrap` | Equivalent of the `editor.soft-wrap.max-wrap` option for diagnostics | 0 to 65535 | `20` |
| `max-diagnostics` | Maximum number of diagnostics to render inline for a given line | 0 or more | `10` |
<!-- ANCHOR_END: inline-diagnostics -->

<!-- ANCHOR: word-completion -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Whether word completion is enabled | `true`, `false` | `true` |
| `trigger-length` | Number of word characters to type before triggering completion | 1 to 255 | `7` |
<!-- ANCHOR_END: word-completion -->

<!-- ANCHOR: workspace-trust -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `level` | What is trusted in every workspace without a grant | `none`: nothing<br>`servers`: language servers and debug adapters may start<br>`insecure`: everything (discouraged) | `"servers"` |
| `prompt` | Whether to show a modal when opening a file in an untrusted workspace. The `[⚠]` indicator is shown regardless | `true`, `false` | `true` |
| `trusted` | Glob patterns whose matching workspaces are trusted without a grant (discouraged). `~` and environment variables are expanded | A list of text values | `[]` |
<!-- ANCHOR_END: workspace-trust -->

<!-- ANCHOR: statusline-elements -->
| Key | Description |
| --- | --- |
| `mode` | The current editor mode (`mode.normal`/`mode.insert`/`mode.select`) |
| `spinner` | A progress spinner indicating LSP activity |
| `file-name` | The path/name of the opened file |
| `file-absolute-path` | The absolute path/name of the opened file |
| `file-base-name` | The basename of the opened file |
| `current-working-directory` | The name of the current working directory, without its parents |
| `file-modification-indicator` | The indicator to show whether the file is modified (`[+]` for unsaved changes, `[conflict]` if another program changed the file too, `[deleted]` if the file is gone) |
| `file-encoding` | The encoding of the opened file if it differs from UTF-8 |
| `file-line-ending` | The file line endings (CRLF or LF) |
| `file-indent-style` | The file indentation style |
| `read-only-indicator` | An indicator that shows `[readonly]` when a file cannot be written |
| `total-line-numbers` | The total line numbers of the opened file |
| `file-type` | The type of the opened file |
| `diagnostics` | The number of diagnostics in the opened file, for the severities in `diagnostics` |
| `workspace-diagnostics` | The number of diagnostics in the workspace, for the severities in `workspace-diagnostics` |
| `selections` | The primary selection index out of the number of active selections |
| `primary-selection-length` | The number of characters currently in primary selection |
| `position` | The cursor position |
| `position-percentage` | The cursor position as a percentage of the total number of lines |
| `separator` | The text set in `separator` |
| `spacer` | Inserts a space between elements (multiple/contiguous spacers may be specified) |
| `version-control` | The current branch name or detached commit hash of the opened workspace |
| `register` | The current selected register |
| `code-action-hint` | Indicator for when code actions are available |
<!-- ANCHOR_END: statusline-elements -->

