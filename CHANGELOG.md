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

# 26.12 (unreleased)

The first version of Nelix.

Breaking changes:

- The editor is now called Nelix and its command is `nlx`
- Configuration is read from the `nelix` config directory (`~/.config/nelix` on Linux and macOS, `%AppData%\nelix` on Windows)
- Project-local configuration is read from `.nelix/`
- Bundled themes from other projects moved to `runtime/themes/third-party`; their names are unchanged
- The default theme is now based on gruvbox dark; the previous one is available as `helix`
- Environment variables use the `NELIX_` prefix, for example `NELIX_RUNTIME`

Commands:

- `:reload-all` keeps buffers with unsaved changes and lists them, instead of discarding the changes

Usability improvements:

- Files open sooner, because syntax highlighting is prepared in the background
- Typing in large files is much faster
- Files with very long lines, such as minified JavaScript, are usable
- Opening another file from the same git repository is faster
- Creating, renaming and deleting files no longer freezes the editor while a language server replies

Fixes:

- Renaming a folder updates the paths of the open files inside it
- Files and folders can be moved to a different drive or filesystem
- Selecting a surrounding pair works with the cursor on its opening bracket
- Bad data from language servers, debug adapters or the environment no longer crashes the editor

Packaging:

- Building needs Rust 1.100.1 or newer
- The Nix flake evaluates again
