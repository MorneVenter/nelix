# Theme scopes

A [theme](./themes.md) gives each of these a style. If one has none, the scope with a
shorter name is used: `keyword` for `keyword.control`.

## Code

`:tree-sitter-highlight-name` shows the scope of the code under the cursor. These are
also the names to use in [highlight queries](./guides/highlights.md).

| Scope | For |
| --- | --- |
| `attribute` | Attributes, such as those of an HTML tag |
| `type` | Types |
| `type.builtin` | Types that the language defines, such as `int` |
| `type.parameter` | Type parameters, such as `T` |
| `type.enum` | Enums |
| `type.enum.variant` | Variants of an enum |
| `constructor` | Constructors, and names of types where a value is made |
| `constant` | Constants |
| `constant.builtin` | Special constants, such as `true` and `nil` |
| `constant.builtin.boolean` | `true` and `false` |
| `constant.character` | Characters, such as `'a'` |
| `constant.character.escape` | Escapes, such as `\n` |
| `constant.numeric` | Numbers |
| `constant.numeric.integer` | Whole numbers |
| `constant.numeric.float` | Numbers with a decimal point |
| `string` | Strings |
| `string.regexp` | Regular expressions |
| `string.special` | Strings with a meaning |
| `string.special.path` | Paths of files |
| `string.special.url` | Web addresses |
| `string.special.symbol` | Symbols in Ruby, atoms in Erlang, keywords in Clojure |
| `comment` | Comments |
| `comment.line` | Comments of one line |
| `comment.line.documentation` | Documentation in line comments, such as `///` in Rust |
| `comment.block` | Block comments such as `/* */` |
| `comment.block.documentation` | Documentation in block comments, such as `/** */` |
| `comment.unused` | Unused variables and patterns, such as `_foo` |
| `variable` | Variables |
| `variable.mutable` | Variables that can change, such as with `mut` in Rust |
| `variable.builtin` | Variables of the language itself, such as `self` and `this` |
| `variable.builtin.mutable` | The same, if they can change, such as `mut self` |
| `variable.parameter` | Parameters of functions |
| `variable.parameter.mutable` | Parameters that can change |
| `variable.other` | Other variables |
| `variable.other.member` | Fields of a struct or object |
| `variable.other.member.private` | Private fields that are written differently, such as `#name` in JavaScript |
| `label` | Labels, and names such as `.class` and `#id` in CSS |
| `punctuation` | Punctuation |
| `punctuation.delimiter` | Commas, colons and so on |
| `punctuation.bracket` | Brackets of all kinds |
| `punctuation.special` | Brackets of an interpolation in a string |
| `keyword` | Keywords |
| `keyword.control` | Keywords that decide what runs next |
| `keyword.control.conditional` | `if`, `else` |
| `keyword.control.repeat` | `for`, `while`, `loop` |
| `keyword.control.import` | `import`, `export` |
| `keyword.control.return` | `return` |
| `keyword.control.exception` | `try`, `catch`, `throw` |
| `keyword.operator` | `or`, `in` |
| `keyword.directive` | Instructions for the compiler, such as `#if` in C |
| `keyword.function` | `fn`, `func` |
| `keyword.storage` | Keywords about how something is stored |
| `keyword.storage.type` | `class`, `let`, `var` and so on |
| `keyword.storage.modifier` | `static`, `const`, `mut` and so on |
| `operator` | `\|\|`, `+=`, `>` |
| `function` | Functions, where they are defined and called |
| `function.public` | Definitions of public functions |
| `function.builtin` | Functions that the language defines |
| `function.method` | Methods, where they are defined and called |
| `function.method.public` | Definitions of public methods |
| `function.method.private` | Private methods that are written differently, such as `#run()` in JavaScript |
| `function.macro` | Macros, such as `println!` in Rust |
| `function.special` | Special functions, such as macros in C |
| `tag` | Tags, such as `body` in HTML |
| `tag.builtin` | Tags that the language defines |
| `namespace` | Modules, packages and namespaces |
| `special` | What doesn't fit elsewhere, such as `derive` in Rust. Also the letters that match in a list |
| `markup` | Text in Markdown and similar languages |
| `markup.heading` | Headings |
| `markup.heading.marker` | The sign before a heading, such as `##` |
| `markup.heading.1` to `markup.heading.6` | Headings of level 1 to 6 |
| `markup.list` | Lists |
| `markup.list.unnumbered` | Lists with bullets |
| `markup.list.numbered` | Lists with numbers |
| `markup.list.checked` | Items that are ticked |
| `markup.list.unchecked` | Items that aren't ticked |
| `markup.bold` | Bold text |
| `markup.italic` | Italic text |
| `markup.strikethrough` | Text that is crossed out |
| `markup.link` | Links |
| `markup.link.url` | The address of a link |
| `markup.link.label` | The name of a link that is defined elsewhere |
| `markup.link.text` | The text of a link or image |
| `markup.quote` | Quotes |
| `markup.raw` | Code |
| `markup.raw.inline` | Code in a sentence |
| `markup.raw.block` | Blocks of code |
| `diff` | Changes |
| `diff.plus` | What was added |
| `diff.plus.gutter` | The mark for added lines in the gutter |
| `diff.minus` | What was deleted |
| `diff.minus.gutter` | The mark for deleted lines in the gutter |
| `diff.plus.line` | New lines in a side-by-side diff. Without it, a light shade of `diff.plus` |
| `diff.plus.text` | New words in changed lines. Without it, a stronger shade of `diff.plus` |
| `diff.minus.line` | Old lines in a side-by-side diff. Without it, a light shade of `diff.minus` |
| `diff.minus.text` | Old words in changed lines. Without it, a stronger shade of `diff.minus` |
| `diff.conflict.ours` | Our side of a merge conflict in the text. Without it, a light shade of `diff.plus` |
| `diff.conflict.base` | The original text in a conflict, if git writes it. Without it, a light shade of `diff.minus` |
| `diff.conflict.theirs` | Their side of a conflict. Without it, a light shade of `diff.delta` |
| `diff.conflict.marker` | The lines around the sides of a conflict. Without it, `diff.delta.conflict` in bold |
| `diff.delta` | What was changed |
| `diff.delta.moved` | Files that were renamed or moved |
| `diff.delta.conflict` | Merge conflicts |
| `diff.delta.gutter` | The mark for changed lines in the gutter |
| `embedded` | Code inside a string, such as `${name}` |

## The editor

| Scope | For |
| --- | --- |
| `ui.background` | The background of the editor |
| `ui.background.separator` | The line below the input of a list |
| `ui.cursor` | Cursors |
| `ui.cursor.normal` | Cursors in normal mode |
| `ui.cursor.insert` | Cursors in insert mode |
| `ui.cursor.select` | Cursors in select mode |
| `ui.cursor.match` | The bracket that matches the one under the cursor |
| `ui.cursor.primary` | The cursor of the primary selection |
| `ui.cursor.primary.normal` | The same, in normal mode |
| `ui.cursor.primary.insert` | The same, in insert mode |
| `ui.cursor.primary.select` | The same, in select mode |
| `ui.debug.breakpoint` | Breakpoints, in the gutter |
| `ui.debug.active` | The mark of the line where the program stopped, in the gutter |
| `ui.gutter` | The gutter |
| `ui.gutter.selected` | The gutter beside the line with the cursor |
| `ui.gutter.fold` | The marks of lines that can fold. Without it, `ui.linenr` |
| `ui.gutter.fold.closed` | The marks of closed folds. Without it, `ui.gutter.fold`, then `ui.linenr.selected` |
| `ui.linenr` | Line numbers |
| `ui.linenr.selected` | The number of the line with the cursor |
| `ui.statusline` | The status line |
| `ui.statusline.inactive` | The status line of other splits |
| `ui.statusline.normal` | The mode in the status line, in normal mode. Needs [`color-modes`](./editor.md#editor-section) |
| `ui.statusline.insert` | The same, in insert mode |
| `ui.statusline.select` | The same, in select mode |
| `ui.statusline.separator` | The separator in the status line |
| `ui.bufferline` | The line with open files |
| `ui.bufferline.active` | The current file in that line |
| `ui.bufferline.background` | The rest of that line |
| `ui.popup` | Windows with documentation, such as from `Space k` |
| `ui.popup.info` | The window that shows which keys can come next |
| `ui.picker.header` | The names of the columns in a list |
| `ui.picker.header.column` | The name of a column |
| `ui.picker.header.column.active` | The name of the column that you are filtering |
| `ui.window` | The lines between splits |
| `ui.help` | The description of a command |
| `ui.text` | Text without another scope, also in prompts and windows |
| `ui.text.focus` | The selected line in a list |
| `ui.text.inactive` | Text that isn't active, such as suggestions |
| `ui.text.info` | The text in `ui.popup.info` |
| `ui.text.directory` | Folders in completions |
| `ui.text.symlink` | Symbolic links in completions |
| `ui.virtual.ruler` | [`rulers`](./editor.md#editor-section) |
| `ui.virtual.whitespace` | [Whitespace](./editor.md#editorwhitespace-section) that is shown |
| `ui.virtual.indent-guide` | [Indent guides](./editor.md#editorindent-guides-section) |
| `ui.virtual.inlay-hint` | Inlay hints |
| `ui.virtual.inlay-hint.parameter` | Inlay hints for parameters |
| `ui.virtual.inlay-hint.type` | Inlay hints for types |
| `ui.virtual.filler` | The blank rows in a side-by-side diff. Without it, `ui.virtual.whitespace` |
| `ui.virtual.wrap` | The sign before a [wrapped](./editor.md#editorsoft-wrap-section) line |
| `ui.virtual.jump-label` | The labels of `gw` |
| `ui.virtual.fold` | The number of hidden lines beside a closed fold |
| `ui.menu` | Menus, such as completions |
| `ui.menu.selected` | The selected item of a menu |
| `ui.menu.scroll` | The scrollbar: `fg` is the thumb, `bg` the track |
| `ui.selection` | Selections |
| `ui.selection.primary` | The primary selection |
| `ui.highlight` | The line to look at in a preview |
| `ui.highlight.frameline` | The line where the program stopped |
| `ui.cursorline.primary` | The line with the primary cursor. Needs [`cursorline`](./editor.md#editor-section) |
| `ui.cursorline.secondary` | The lines with other cursors |
| `ui.cursorcolumn.primary` | The column of the primary cursor. Needs [`cursorcolumn`](./editor.md#editor-section) |
| `ui.cursorcolumn.secondary` | The columns of other cursors |
| `warning` | The mark for warnings in the gutter |
| `warning.diagnostic.inline` | The text of warnings below or beside the code |
| `error` | The mark for errors in the gutter |
| `error.diagnostic.inline` | The text of errors below or beside the code |
| `info` | The mark for information in the gutter |
| `info.diagnostic.inline` | The text of information below or beside the code |
| `hint` | The mark for hints in the gutter |
| `hint.diagnostic.inline` | The text of hints below or beside the code |
| `diagnostic` | Code with a problem that has no scope of its own |
| `diagnostic.hint` | Code with hints |
| `diagnostic.info` | Code with information |
| `diagnostic.warning` | Code with warnings |
| `diagnostic.error` | Code with errors |
| `diagnostic.unnecessary` | Code that isn't used |
| `diagnostic.deprecated` | Code that is out of date |
| `tabstop` | Places to fill in, in a snippet |
| `markup.normal.completion` | Text in the documentation of a completion |
| `markup.normal.hover` | Text in the documentation from `Space k` |
| `markup.heading.completion` | Headings in the documentation of a completion |
| `markup.heading.hover` | Headings in the documentation from `Space k` |
| `markup.raw.inline.completion` | Code in the documentation of a completion |
| `markup.raw.inline.hover` | Code in the documentation from `Space k` |
