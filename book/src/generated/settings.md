<!-- ANCHOR: editor -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `scrolloff` | Lines to keep visible above and below the cursor when scrolling | 0 or more | `5` |
| `mouse` | Use the mouse | `true`, `false` | `true` |
| `mouse-yank-register` | Register for text that you select with the mouse | A single character | `"*"` |
| `middle-click-paste` | Copy text selected with the mouse, and paste it with a middle click | `true`, `false` | `true` |
| `default-yank-register` | Register to copy to and paste from if you don't choose one. Use `+` for the system clipboard | A single character | `'"'` |
| `scroll-lines` | Lines to scroll for each step of the scroll wheel. The sign makes no difference | A whole number | `3` |
| `shell` | Shell that runs your shell commands | A list of text values | `["sh", "-c"]`, or `["cmd", "/C"]` on Windows |
| `terminal` | Command that opens a terminal for a program you debug, if the debug adapter asks for one. The program and its arguments are added after `args` | A table such as `{ command = "tmux", args = ["split-window"] }` | A new pane inside tmux or WezTerm, a new window on Windows, and otherwise unset |
| `line-number` | How to number the lines | `absolute`: each line's number<br>`relative`: the distance from the current line. When unfocused or in insert mode, line numbers are still absolute | `"absolute"` |
| `cursorline` | Highlight every line with a cursor | `true`, `false` | `false` |
| `cursorcolumn` | Highlight every column with a cursor | `true`, `false` | `false` |
| `continue-comments` | Start a new line inside a comment as a comment too | `true`, `false` | `true` |
| `auto-pairs` | Type the second half of a pair such as brackets or quotes for you. A table replaces the default pairs | `true`, `false`<br>or a table such as `{ '(' = ')', '{' = '}' }` | `true` |
| `auto-completion` | Show completions while you type | `true`, `false` | `true` |
| `path-completion` | Complete paths of files, from the folder of this file or from the root | `true`, `false` | `true` |
| `auto-format` | Format files when they are saved, for languages that have `auto-format` on in `languages.toml` | `true`, `false` | `true` |
| `idle-timeout` | Milliseconds without a key press before Nelix does background work, such as highlighting the symbol under the cursor | 0 or more | `250` |
| `completion-timeout` | Milliseconds between typing a letter and showing completions. Set it to 5 for at once | 0 or more | `250` |
| `preview-completion-insert` | Show the selected completion in the text before you accept it | `true`, `false` | `true` |
| `completion-trigger-len` | Letters to type before completions are shown | 0 to 255 | `2` |
| `completion-replace` | Replace the whole word with a completion, not only the part before the cursor | `true`, `false` | `false` |
| `auto-info` | Show which keys can come next, and other hints | `true`, `false` | `true` |
| `true-color` | Use all colors even if the terminal doesn't seem to support them | `true`, `false` | `false` |
| `undercurl` | Use curly underlines even if the terminal doesn't seem to support them | `true`, `false` | `false` |
| `rulers` | Columns that get a vertical line. A language can have its own in `languages.toml` | A list of numbers, each 0 to 65535 | `[]` |
| `bufferline` | Show the open files in a line at the top | `never`<br>`always`<br>`multiple`: only if more than one buffer is in use | `"never"` |
| `command-line` | Where you type commands, searches and names | `floating`: in a window over the text<br>`bottom`: in the last line of the screen | `"floating"` |
| `file-tree-position` | Where the file tree is | `left`<br>`right`<br>`floating`: in a window over the text, which closes when you open a file | `"left"` |
| `nerd-fonts` | Show icons in the file tree and the command line | `auto`: in Kitty, Ghostty and WezTerm, which bring the icons along<br>`always`: for a terminal that uses a [Nerd Font](https://www.nerdfonts.com)<br>`never` | `"auto"` |
| `color-modes` | Give the mode in the status line a color for each mode | `true`, `false` | `false` |
| `text-width` | Longest line that `:reflow` makes. Also where long lines wrap if `soft-wrap.wrap-at-text-width` is on | 0 or more | `80` |
| `workspace-lsp-roots` | Folders in the workspace that language servers treat as projects of their own. Set this only in `.nelix/config.toml` | A list of text values | `[]` |
| `default-line-ending` | Line ending of new files | `native`: the platform's native line ending (`crlf` on Windows, otherwise `lf`)<br>`lf`<br>`crlf`<br>`ff`: only in builds with the `unicode-lines` feature<br>`cr`: only in builds with the `unicode-lines` feature<br>`nel`: only in builds with the `unicode-lines` feature | `"native"` |
| `insert-final-newline` | End the last line with a line ending when saving | `true`, `false` | `true` |
| `atomic-save` | Save to a new file that then takes the place of the old one, so that nothing is lost if saving is interrupted. Turn this off if another program doesn't notice your changes. Files of other users and in temporary folders are always written in place | `true`, `false` | `true` |
| `trim-final-newlines` | Remove empty lines at the end of the file when saving | `true`, `false` | `false` |
| `trim-trailing-whitespace` | Remove spaces at the ends of lines when saving | `true`, `false` | `false` |
| `popup-border` | Floating windows that have a border | `none`, `all`, `popup`, `menu` | `"none"` |
| `indent-heuristic` | How to indent a new line. If the language doesn't support one, the next is used: `hybrid`, `tree-sitter`, `simple` | `simple`: copies the indentation level from the previous line<br>`tree-sitter`: computes the indentation based on the syntax tree<br>`hybrid`: combines both approaches | `"hybrid"` |
| `jump-label-alphabet` | Characters for the labels of `gw`. The first ones are used most. Each may appear only once | Text | `"abcdefghijklmnopqrstuvwxyz"` |
| `end-of-line-diagnostics` | Show problems at the end of the line if they are at least this serious. `disable` shows none | `disable`, `hint`, `info`, `warning`, `error` | `"hint"` |
| `clipboard-provider` | How to reach the system clipboard, or your own commands for it | `pasteboard`: macOS<br>`wayland`<br>`x-clip`<br>`x-sel`<br>`win32-yank`<br>`tmux`<br>`windows`: only on Windows<br>`termux`<br>`termcode`: the terminal, through OSC 52 codes<br>`none`<br>or a table as shown below | Platform and environment specific |
| `editor-config` | Follow the settings in [EditorConfig](https://editorconfig.org) files | `true`, `false` | `true` |
| `rainbow-brackets` | Give each level of brackets its own color, in languages that support it | `true`, `false` | `false` |
| `kitty-keyboard-protocol` | Use the Kitty keyboard protocol, which tells more keys apart | `auto`: if the terminal supports it<br>`enabled`<br>`disabled` | `"auto"` |
<!-- ANCHOR_END: editor -->

<!-- ANCHOR: statusline -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `left` | Elements on the left | A list of the elements below | `["mode", "spinner", "file-name", "read-only-indicator", "file-modification-indicator"]` |
| `center` | Elements in the middle | A list of the elements below | `[]` |
| `right` | Elements on the right | A list of the elements below | `["diagnostics", "selections", "register", "position", "file-encoding"]` |
| `separator` | The text shown by the `separator` element | Text | `"│"` |
| `mode.normal` | The text shown in the `mode` element for normal mode | Text | `"NOR"` |
| `mode.insert` | The text shown in the `mode` element for insert mode | Text | `"INS"` |
| `mode.select` | The text shown in the `mode` element for select mode | Text | `"SEL"` |
| `diagnostics` | Which problems the `diagnostics` element counts | A list of:<br>`hint`, `info`, `warning`, `error` | `["warning", "error"]` |
| `workspace-diagnostics` | Which problems the `workspace-diagnostics` element counts | A list of:<br>`hint`, `info`, `warning`, `error` | `["warning", "error"]` |
<!-- ANCHOR_END: statusline -->

<!-- ANCHOR: lsp -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Use language servers. If this is off, none of them starts, whatever the language says | `true`, `false` | `true` |
| `offer-setup` | Offer to install the tools for a language when one of its files is opened for the first time | `true`, `false` | `true` |
| `display-messages` | Show messages from language servers below the status line | `true`, `false` | `true` |
| `display-progress-messages` | Show below the status line what language servers are doing, not only that they are busy | `true`, `false` | `false` |
| `auto-signature-help` | Show the parameters of a function while you type a call | `true`, `false` | `true` |
| `auto-document-highlight` | Highlight the other uses of the symbol under the cursor | `true`, `false` | `false` |
| `display-inlay-hints` | Show hints between the code, such as inferred types. Some language servers have a setting of their own that must be on too | `true`, `false` | `false` |
| `inlay-hints-length-limit` | Longest inlay hint to show in full. The rest is cut off and replaced by `…` | 1 to 255 | Unset |
| `display-color-swatches` | Show a sample beside each color in the code | `true`, `false` | `true` |
| `display-signature-help-docs` | Show the documentation of the function with its parameters | `true`, `false` | `true` |
| `snippets` | Offer completions with places to fill in. After you change this, run `:lsp-restart` | `true`, `false` | `true` |
| `goto-reference-include-declaration` | Include the declaration in the list of references | `true`, `false` | `true` |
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
| `hidden` | Leave out hidden files | `true`, `false` | `true` |
| `follow-symlinks` | Follow symbolic links | `true`, `false` | `true` |
| `deduplicate-links` | Leave out symbolic links to files that are in the list already | `true`, `false` | `true` |
| `parents` | Read ignore files in the folders above too | `true`, `false` | `true` |
| `ignore` | Leave out what `.ignore` files list | `true`, `false` | `true` |
| `git-ignore` | Leave out what `.gitignore` files list | `true`, `false` | `true` |
| `git-global` | Leave out what your global `.gitignore` lists, the file that `core.excludesFile` in the git config names | `true`, `false` | `true` |
| `git-exclude` | Leave out what `.git/info/exclude` lists | `true`, `false` | `true` |
| `max-depth` | How many folders deep to look | 0 or more | Unset |
<!-- ANCHOR_END: file-picker -->

<!-- ANCHOR: file-explorer -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `hidden` | Leave out hidden files | `true`, `false` | `false` |
| `follow-symlinks` | Follow symbolic links | `true`, `false` | `false` |
| `parents` | Read ignore files in the folders above too | `true`, `false` | `false` |
| `ignore` | Leave out what `.ignore` files list | `true`, `false` | `false` |
| `git-ignore` | Leave out what `.gitignore` files list | `true`, `false` | `false` |
| `git-global` | Leave out what your global `.gitignore` lists, the file that `core.excludesFile` in the git config names | `true`, `false` | `false` |
| `git-exclude` | Leave out what `.git/info/exclude` lists | `true`, `false` | `false` |
| `flatten-dirs` | Show a folder with only one folder in it as one item | `true`, `false` | `true` |
<!-- ANCHOR_END: file-explorer -->

<!-- ANCHOR: buffer-picker -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `start-position` | The file that is selected when the list opens | `current`: the current buffer<br>`previous`: the buffer used before it | `"current"` |
<!-- ANCHOR_END: buffer-picker -->

<!-- ANCHOR: auto-save -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `focus-lost` | Save when you go to another window. The terminal must support focus events | `true`, `false` | `false` |
| `after-delay.enable` | Save a moment after the last change | `true`, `false` | `false` |
| `after-delay.timeout` | Milliseconds between the last change and saving | 0 or more | `3000` |
<!-- ANCHOR_END: auto-save -->

<!-- ANCHOR: search -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `smart-case` | Match upper and lowercase alike, unless the pattern has a capital letter | `true`, `false` | `true` |
| `wrap-around` | Go on from the other end of the file after the last match | `true`, `false` | `true` |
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
| `render` | Show a line for each level of indentation | `true`, `false` | `false` |
| `character` | Character that the lines are drawn with | A single character | `"│"` |
| `skip-levels` | Levels of indentation without a line, from the left | 0 to 255 | `0` |
<!-- ANCHOR_END: indent-guides -->

<!-- ANCHOR: gutters -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `layout` | The gutters to display, from left to right. Use `spacer` for space between them and before the text | A list of:<br>`diagnostics`: marks for diagnostics and other features such as breakpoints<br>`line-numbers`: line numbers<br>`spacer`: an empty column<br>`diff`: changes since the last commit<br>`code-action-hint`: a mark where a code action is available<br>`folds`: marks for lines that can fold, which can be clicked | `["diagnostics", "spacer", "line-numbers", "folds", "diff"]` |
| `line-numbers.min-width` | Smallest width of the line numbers, in characters | 0 or more | `3` |
<!-- ANCHOR_END: gutters -->

<!-- ANCHOR: soft-wrap -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Show long lines on several rows | `true`, `false` | `false` |
| `max-wrap` | Maximum free space left at the end of the line. Never more than a quarter of the width of the view | 0 to 65535 | `20` |
| `max-indent-retain` | Maximum indentation to carry over when soft wrapping a line. Never more than two fifths of the width of the view | 0 to 65535 | `40` |
| `wrap-indicator` | Text inserted before soft wrapped lines, highlighted with `ui.virtual.wrap` | Text | `"↪ "` |
| `wrap-at-text-width` | Wrap at `text-width` instead of the edge of the window | `true`, `false` | `false` |
<!-- ANCHOR_END: soft-wrap -->

<!-- ANCHOR: smart-tab -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | In insert mode, `Tab` goes to the end of the part of the code you are in, unless only spaces are to the left of the cursor. Shift-Tab always inserts a tab | `true`, `false` | `true` |
| `supersede-menu` | `Tab` does this even while a menu such as the completions is open. You then choose from the menu with the arrow keys or Ctrl-n and Ctrl-p | `true`, `false` | `false` |
<!-- ANCHOR_END: smart-tab -->

<!-- ANCHOR: inline-diagnostics -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `cursor-line` | Show problems below the line with the cursor if they are at least this serious. `disable` shows none. They appear a moment after you go to the line, and not in insert mode | `disable`, `hint`, `info`, `warning`, `error` | `"warning"` |
| `other-lines` | Show problems below the other lines if they are at least this serious. `disable` shows none | `disable`, `hint`, `info`, `warning`, `error` | `"disable"` |
| `min-diagnostic-width` | Smallest width for the text. In a narrower window, no problems are shown below the code | 0 to 65535 | `40` |
| `prefix-len` | Length of the line `─` before the text | 0 to 65535 | `1` |
| `max-wrap` | The same as `soft-wrap.max-wrap`, for this text | 0 to 65535 | `20` |
| `max-diagnostics` | Most problems to show for one line | 0 or more | `10` |
<!-- ANCHOR_END: inline-diagnostics -->

<!-- ANCHOR: word-completion -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `enable` | Offer words from open files as completions | `true`, `false` | `true` |
| `trigger-length` | Letters to type before words are offered | 1 to 255 | `7` |
<!-- ANCHOR_END: word-completion -->

<!-- ANCHOR: workspace-trust -->
| Key | Description | Values | Default |
| --- | --- | --- | --- |
| `level` | What every workspace may do before you trust it | `none`: nothing<br>`servers`: language servers and debug adapters may start<br>`insecure`: everything (discouraged) | `"servers"` |
| `prompt` | Ask whether to trust a workspace. The `[⚠]` mark is shown either way | `true`, `false` | `true` |
| `trusted` | Patterns for the paths of workspaces to trust without asking (discouraged). `~` and environment variables work | A list of text values | `[]` |
<!-- ANCHOR_END: workspace-trust -->

<!-- ANCHOR: statusline-elements -->
| Key | Description |
| --- | --- |
| `mode` | The mode, in the words of `mode.normal`, `mode.insert` and `mode.select` |
| `spinner` | A spinner while a language server is busy |
| `file-name` | The path of the file |
| `file-absolute-path` | The full path of the file |
| `file-base-name` | The name of the file, without its folder |
| `current-working-directory` | The name of the current directory |
| `file-modification-indicator` | The indicator to show whether the file is modified (`[+]` for unsaved changes, `[conflict]` if another program changed the file too, `[deleted]` if the file is gone) |
| `file-encoding` | The encoding of the file, if it isn't UTF-8 |
| `file-line-ending` | The line ending of the file, such as CRLF or LF |
| `file-indent-style` | How the file is indented |
| `read-only-indicator` | `[readonly]` if the file can't be saved |
| `total-line-numbers` | The number of lines in the file |
| `file-type` | The language of the file |
| `diagnostics` | The number of problems in the file, of the kinds in `diagnostics` |
| `workspace-diagnostics` | The number of problems in the workspace, of the kinds in `workspace-diagnostics` |
| `selections` | The number of selections, and which one is the primary one |
| `primary-selection-length` | The number of characters in the primary selection |
| `position` | The line and column of the cursor |
| `position-percentage` | How far down the file the cursor is, as a percentage |
| `separator` | The text set in `separator` |
| `spacer` | A space. You can use several |
| `version-control` | The git branch, or the commit if there is no branch |
| `register` | The register you chose |
| `code-action-hint` | A mark when there are code actions at the cursor |
<!-- ANCHOR_END: statusline-elements -->

