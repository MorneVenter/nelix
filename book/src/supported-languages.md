# Languages

These are the languages that Nelix knows. The language server in the last column is
used if it is installed. Nelix can [install some of them for
you](./language-setup.md).

What the columns mean:

- **Syntax Highlighting**: colors, and selecting [along the
  syntax](./editing.md#the-syntax-tree)
- **Treesitter Textobjects**: [selecting](./editing.md#text-objects) and moving by
  function, type, argument and so on
- **Auto Indent**: indenting a new line by the syntax. In other languages, a new line
  copies the indentation above it
- **Code Navigation Tags**: `Space s` lists functions and types without a language
  server
- **Rainbow Brackets**: [`rainbow-brackets`](./editor.md#editor-section) works
- **Folds**: [folding](./folding.md) follows the syntax. In other languages, it follows
  the indentation

`nlx --health languages` shows this table for your computer, with what is installed.

{{#include ./generated/lang-support.md}}
