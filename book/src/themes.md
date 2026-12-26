# Themes

Press `Space ,` and choose **Theme**. The editor shows each theme as you move through
the list, and you can type to search. There are more than 200.

`:theme onedark` changes the theme until you close Nelix.

The default theme is based on Gruvbox. If you come from Helix and miss its colors,
choose `helix`.

## Light and dark

Nelix can switch along with your system, if your terminal tells it about [dark and
light mode](https://github.com/contour-terminal/contour/blob/master/docs/vt-extensions/color-palette-update-notifications.md).
Name a theme for each in `config.toml`:

```toml
[theme]
light = "catppuccin_latte"
dark = "catppuccin_frappe"
```

If the terminal doesn't say, Nelix uses `dark`. Add `fallback` to use another one.

## Make your own

The easiest way is to change a theme you like.

1. Create a file in the `themes` folder of your config directory, for example
   `~/.config/nelix/themes/mine.toml`. On Windows, this is
   `%AppData%\nelix\themes\mine.toml`.
2. Say which theme to start from, and what to change:

   ```toml,theme
   inherits = "gruvbox"

   "comment" = { fg = "green", modifiers = ["italic"] }
   "ui.cursorline.primary" = { bg = "shade" }

   [palette]
   green = "#8ec07c"
   shade = "#32302f"
   ```

3. Choose `mine` in the settings menu, or run `:theme mine`. After you change the
   file, run `:config-reload` to see the result.

Leave out `inherits` to start from nothing. `default` and `base16_default` can't be used
as the name of your theme.

### Styles

Each line gives a style to a scope: a kind of code, or a part of the editor.
[Theme scopes](./theme-scopes.md) lists them. If a scope has no style, the one with a
shorter name is used: `function` for `function.builtin`.

`:tree-sitter-highlight-name` shows the scope of the code under the cursor.

A style is a color for the text, or a table with one or more of these:

| Key | What it sets |
| --- | --- |
| `fg` | Color of the text |
| `bg` | Color behind the text |
| `underline` | A table with `color` and `style` |
| `modifiers` | A list of other effects |

```toml,theme
"keyword" = "#fb4934"
"ui.text.focus" = { fg = "#ebdbb2", bg = "#504945" }
"error" = { fg = "#fb4934", underline = { color = "#fb4934", style = "curl" }, modifiers = ["bold"] }
```

A name with a dot must be in quotes.

Underlines can be `line`, `curl`, `dashed`, `dotted` or `double_line`. Modifiers are
`bold`, `dim`, `italic`, `reversed`, `hidden`, `crossed_out`, `slow_blink` and
`rapid_blink`. Not every terminal shows all of them.

### Colors

Write a color as `#rrggbb` or `#rgb`, or give it a name under `[palette]` and use
that. Put `[palette]` at the end, because everything after it belongs to it.

```toml,theme
"ui.background" = { bg = "paper" }
"ui.text" = "ink"

[palette]
paper = "#fbf1c7"
ink = "#3c3836"
```

These names are the 16 colors of the terminal, unless your palette changes them:
`default`, `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `gray`,
`light-red`, `light-green`, `light-yellow`, `light-blue`, `light-magenta`,
`light-cyan`, `light-gray` and `white`.

### Rainbow brackets

`rainbow` is a list of styles, one for each level of brackets. It is used if
`rainbow-brackets` is on in the [settings](./editor.md#editor-section). With an
empty list, brackets keep their normal colors.

```toml,theme
rainbow = ["#fb4934", "#fabd2f", "#8ec07c", { fg = "#83a598", modifiers = ["bold"] }]
```

### Share it

To see how others did it, look at the [default
theme](https://github.com/MorneVenter/nelix/blob/master/theme.toml) and the [bundled
ones](https://github.com/MorneVenter/nelix/tree/master/runtime/themes/third-party).
Good themes are welcome in Nelix: see [how to help](./guides/index.md).
