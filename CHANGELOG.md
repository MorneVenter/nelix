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
