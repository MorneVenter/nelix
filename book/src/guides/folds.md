# Adding Fold Queries

`folds.scm` queries tell Nelix which parts of a file can [fold](../folding.md).
Languages without one fold by indentation.

Query files should be placed in `runtime/queries/{language}/folds.scm` when
contributing to Nelix. Like other query files, `folds.scm` may reuse another
language's with `; inherits: <lang>` on the first line.

## Captures

### `@fold`

Marks a node that can fold. The line that the node starts on stays visible, and
the lines below it are hidden:

```scm
[
  (function_item)
  (block)
  (arguments)
] @fold
```

Capture everything that is worth folding, however small: a node on a single line
is ignored. If several nodes start on the same line, the longest one folds.

Nelix handles these cases by itself:

- A last line that only closes the node, such as `}`, `end` or `</div>`, stays
  visible.
- If the first line is just a `{`, the line above it stays visible instead.

### `@fold.group`

Marks nodes that become one fold when they are on lines that follow each other.
Use this for line comments and imports. A blank line starts a new fold:

```scm
(line_comment) @fold.group
```

### `@fold.start`

Marks a node inside `@fold` where the fold should start, if that isn't the first
line of `@fold`.

```scm
(function_declaration
  name: (_) @fold.start
  body: (_) @fold)
```

Captures that start with `_` are only for use in predicates. Other captures are
an error.

## Speed

Nelix runs the query whenever it draws the screen, but only for the visible
lines. Some patterns make tree-sitter search the whole file each time, which is
slow in a large one. Avoid patterns that start with a wildcard, such as
`(_ body: (_) @fold)`, and patterns for several neighboring nodes, such as
`(comment)+`.

## Testing

Run `cargo xtask query-check <language>` to check a query against the grammar.
Then open a file, press `zF` and look at what is left.

`nelix-core/tests/folds.rs` has an example of what should fold for each language.
