<!--
# YY.0M (YYYY-0M-0D)

Breaking changes:

Features:

Commands:

Usability improvements:

Fixes:

Themes:

New languages:

Updated languages and queries:

Packaging:
-->

# Unreleased

Breaking changes:

- The list of changed files moved from `Space g` to `Space g g`, because `Space g` opens the new git menu

Features:

- [Review changes with git](https://morneventer.github.io/nelix/git.html) with `Space g`: undo, stage and unstage one change or a whole file, also before you save. Marks in the gutter, the list of changed files and the file tree show what is staged
- See who changed a line and why with `Space g b`, and what else that commit changed
- Compare a file with the last commit side by side with `Space g d`, or with an older commit with `Space g h`. You can edit your side, and the comparison follows
- Merge conflicts have colors. `]n` and `[n` go between them, and `Space g o`, `Space g t` and `Space g a` keep ours, theirs or both
- All matches of a search are marked, and the status line shows which one is selected and how many there are
- `Space o` lists the files you had open before, also after a restart
- `Alt-j` and `Alt-k` move the selected lines down and up
- Splits can be resized with `Ctrl-w` and `<`, `>`, `+` or `-`, or by dragging the line between them. `Ctrl-w =` makes them equal

Usability improvements:

- "Compare" shows both versions side by side when another program changed a file you were editing
- Click a name in the line with open files to go to it. The line scrolls, so that the current file is always visible
- The file tree shows folders with an open or closed icon where icons are on, without an arrow
- In the file tree, `o` opens, `c` copies, `q` closes the tree, `P` goes to the folder around an item, `W` closes all folders, `E` opens everything in a folder, and `]g` and `[g` go between changed files

Fixes:

- Unusual text no longer crashes the editor in Agda, Beancount, Crystal, Gren, Ink, Koka, Koto, Luau, Mojo, Nickel, Python, Snakemake, Swift, TLA+, Typst, Vento, WESL and YAML files
- TSX files keep their colors while they have a syntax error. Some errors made the parser run until it gave up

Updated languages and queries:

- 20 grammars, among them KDL (version 2), Lean, Mojo, PowerShell, RPM spec, Snakemake and Vento. Current syntax of these languages now has the right colors
- Mojo: the grammar reads the current language, which has `def` and no `fn`, `alias`, `owned` or `inout`
- Ripple: `.tsrx` files, with indentation and text objects
- RPM spec: scripts in a spec file have colors

Packaging:

- The Nix flake builds again. It uses the Rust version Nelix is developed with, not the older one in nixpkgs

# 26.12 (2026-12-26)

The first version of Nelix, and a beta. It is ready to try for daily work, but expect some rough edges, and keep files you care about in version control. Please [report](https://github.com/MorneVenter/nelix/issues) what goes wrong or gets in your way.

[Install it](https://morneventer.github.io/nelix/install.html), then run `nlx --tutor` or spend [your first hour](https://morneventer.github.io/nelix/first-hour.html) with the guide.

Nelix is derived from [Helix](https://github.com/helix-editor/helix), and the changes below are compared with it. If you use Helix, read [how to move over](https://morneventer.github.io/nelix/from-helix.html).

Known problems:

- Unusual text in a Python, Swift, Gren, Typst or VHDL file can crash the editor, because of mistakes in the grammars for these languages. Save your work often
- Some TSX files with syntax errors have no colors until the error is fixed
- Breakpoints stay on their line number when you add or remove lines above them
- Snippets leave out variables such as `$TM_FILENAME`
- Reopening the last picker with `Space '` can list buffers that you closed
- Mistakes in a theme are only reported in the log
- macOS and Windows warn about files that you download in a browser, because Nelix has no paid certificate. The [install guide](https://morneventer.github.io/nelix/install.html#if-macos-or-windows-warns-you) says what to do

Breaking changes:

- The editor is now called Nelix and its command is `nlx`
- Configuration is read from the `nelix` config directory (`~/.config/nelix` on Linux and macOS, `%AppData%\nelix` on Windows)
- Project-local configuration is read from `.nelix/`
- Bundled themes from other projects moved to `runtime/themes/third-party`; their names are unchanged
- The default theme is now based on gruvbox dark; the previous one is available as `helix`
- Environment variables use the `NELIX_` prefix, for example `NELIX_RUNTIME`

Features:

- Code folding: `zf` closes and opens the fold at the cursor, `zF` closes all folds and `zO` opens them. Marks in the gutter show what can fold and can be clicked. 15 popular languages fold by syntax, and others by indentation
- A file tree beside the editor: `Space e` opens it, goes to it or closes it. Browse, filter, create, rename, copy, move and delete files from the keyboard, or use the mouse. It shows what changed in git and follows other programs. Deleted files go to the trash, and nothing is replaced or permanently deleted without asking. `Space .` still opens the file explorer picker
- The file tree can be on the right or in a floating window, with `file-tree-position`. It has icons for files and folders in terminals that bring these along, and in others with `nerd-fonts = "always"`
- Commands, searches and names are typed in a floating window, with completions and help in it. `command-line = "bottom"` returns to the last line of the screen
- Open files follow changes that other programs make. Unsaved changes are never overwritten: the file is marked `[conflict]`, and `:w` lets you compare the versions and choose one. Files that are gone are marked `[deleted]` and stay open
- The change marks in the gutter and the branch name follow git commands that you run elsewhere
- Language servers hear about files that other programs change
- A settings menu, opened with `Space ,` or `:settings`. It has every setting with its description, shows a change while you choose it, and saves to your config files without touching the rest of them
- A theme browser and a key binding editor in the settings menu, which shows what new keys would replace
- Nelix sets up 15 languages by itself: Rust, Python, TypeScript, JavaScript, Go, C, C++, Java, C#, Lua, Bash, HTML, CSS, JSON and YAML. It offers this when you open a file, and installs the language server, linter and formatter
- Installed tools can be updated, rolled back and removed on the Languages page of the menu
- A mistake in `config.toml` or `languages.toml` no longer turns off the whole file. Nelix leaves out the wrong value, names its line and offers to correct it
- A new [documentation site](https://morneventer.github.io/nelix/), with a guide for the first hour, guides for people who come from Vim or Helix, and lists of all keys, commands and settings. It shows the latest release, and the development version is one click away
- The tutorial, `nlx --tutor`, is rewritten. It is shorter, and has lessons for the file tree, folding and settings

Commands:

- `toggle_fold`, `fold_all` and `open_all_folds`
- `file_tree`
- `:settings` and `settings_menu` on `Space ,`
- `:reload-all` keeps buffers with unsaved changes and lists them, instead of discarding the changes

Usability improvements:

- The descriptions of commands, settings and `nlx` options say more clearly what they do
- Files open sooner, because syntax highlighting is prepared in the background
- Typing in large files is much faster, and so is starting a new line
- Files with very long lines, such as minified JavaScript, are usable
- Opening another file from the same git repository is faster
- Creating, renaming and deleting files no longer freezes the editor while a language server replies
- Renaming a symbol, accepting a completion and running a code action no longer freeze it either. Imports for a completion are added when they arrive
- Shell commands no longer freeze the editor. Press `Esc` or `Ctrl-c` to stop one, along with everything it started
- Quitting, closing a buffer and reloading no longer freeze the editor while files are formatted, saved or moved. Press `Esc` or `Ctrl-c` to stop waiting and keep editing
- A slow clipboard program no longer freezes the editor when yanking, pasting or replacing. Press `Esc` or `Ctrl-c` to stop a paste
- `%sh{}` in the arguments of a formatter no longer freezes the editor
- A slow or silent debug adapter no longer freezes the editor
- A formatter that hangs no longer blocks saving or quitting. After 5 seconds the file is saved unformatted
- Commands run from the command palette can open pickers and prompts
- `:config-reload` starts language servers that were added or turned on
- `nlx --health <language>` says how to get a language to work

Fixes:

- Renaming a folder updates the paths of the open files inside it
- Files and folders can be moved to a different drive or filesystem
- Selecting a surrounding pair works with the cursor on its opening bracket
- Bad data from language servers, debug adapters or the environment no longer crashes the editor
- Crashes with long prompts, snippets, repeated completions, very small windows and mappings that close the last window
- Edits that a language server sends for a moved file are dropped if the text has changed meanwhile, instead of ending up in the wrong place
- `:q` right after `:w` waits for the save instead of reporting unsaved changes
- Reloading while a file is being saved no longer loses text, and one failed save no longer drops the others on exit
- The diagnostic pickers leave out language servers whose diagnostics are turned off with `except-features` or `only-features`
- An error while formatting a selection is shown
- Jumping to a stack frame finds the right column after characters such as emoji
- Saving keeps the owner of a file and works with `crontab -e`
- A large file no longer loses its highlighting for good when it is slow to parse
- `:get`, `:set` and `:toggle` work for all soft-wrap settings, and several of them can be used in one mapping
- `:set whitespace.render all` works when `whitespace.render` was a table
- `goto_file` ignores punctuation after a path
- Functions and other textobjects at the end of a file without a final newline can be selected
- In insert mode, the key that breaks off a key sequence keeps its own meaning
- Failed renames and code actions show a message
- Selecting, splitting and filtering selections (`s`, `S`, `Alt-s`, `K` and `Alt-K`) keep the primary selection and the direction of each one
- `Ctrl-d` and `Ctrl-u` move the cursor as far as the view when diagnostics are shown between lines
- Completing in the middle of a prompt replaces the word at the cursor and keeps the text after it
- An edit for several files from a language server is not applied at all if a part of it can't be
- Files opened while their language server starts are sent to it once, and each project gets its own server if the server supports only one
- Language server positions are right in files with a carriage return on its own
- Files in folders with spaces in their name can be completed after `:open` and similar commands
- Completions from language servers no longer repeat a prefix that is already there, such as `$` or `foo-`
- Global search lists its results in the same order each time, sorted by path
- The preview of a location from a language server shows the right lines in files with a carriage return on its own
- Lines pasted after a last line without a line ending start on a new line
- Sections in `.editorconfig` with characters such as `資料` before a `[0-9]`, numbers such as `0___1` and themes with `rainbow = []` no longer crash the editor
- Incrementing a number such as `0_001` keeps its leading zeros
- Pasting from the clipboard gives what another program copied, also if that starts with what you yanked before
- Restarting a debug session works after the program ended, and breakpoints no longer jump to the first line

Updated languages and queries:

- 154 tree-sitter grammars are updated, with better parsing for Kotlin, Swift, Perl, Scala, C#, SQL and others

Packaging:

- Nelix can be installed with a script on Linux and macOS, and from an archive on Windows
- The Debian package and the AppImage are also available for Arm
- Every download has a checksum and a signed build record
- Building needs Rust 1.100.1 or newer
- The Nix flake evaluates again
