# Folding

Folding hides the lines of a function, block, list, comment or group of imports,
and leaves its first line on the screen with a note such as `… 24 lines`.

| Keys | What it does |
| --- | --- |
| `zf` | Open the fold at the cursor, or close the innermost one around the cursor |
| `zF` | Close all folds |
| `zO` | Open all folds |

The gutter marks each line that can fold with `▾`, and each closed fold with `▸`.
Click a mark to close or open the fold.

When you open a fold, the folds inside it stay as they were. Each split has its
own folds, so you can fold a file in one split and read it in another.

## Moving and editing

- Moving up or down steps over a closed fold as if it were one line. So do
  selecting lines with `x`, and adding cursors with `C`.
- Anything else that puts the cursor in hidden text opens the fold: a search
  result, a jump, a diagnostic, or moving to the next word. If you cancel a
  search, the fold closes again.
- If a selection starts above a closed fold and ends below it, the hidden lines
  are selected too. Deleting, copying or indenting the selection includes them.
- Selecting only the first line of a closed fold doesn't select the hidden lines.

Folds stay in place when you edit around them, undo or reload the file. They
aren't kept when you close the file.

## Where code can fold

Folds follow the syntax of the code in languages with fold queries. These are
marked in the [languages table](./supported-languages.md). In all other files,
lines fold when the lines below them are indented further.

To change how folds look, see the `fold` scopes in [theme scopes](./theme-scopes.md#the-editor).
To hide the marks, leave `folds` out of the [gutters](./editor.md#editorgutters-section).
