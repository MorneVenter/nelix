# Fold queries

`folds.scm` says which parts of a file can [fold](../folding.md). A language without one
folds by indentation.

```tsq,rust
[
  (function_item)
  (block)
  (arguments)
] @fold

[
  (use_declaration)
  (line_comment)
] @fold.group
```

| Capture | What it marks |
| --- | --- |
| `@fold` | A part that can fold. Its first line stays on the screen |
| `@fold.group` | Parts that fold together when they are on lines below each other, such as imports. An empty line starts a new group |
| `@fold.start` | A part inside `@fold` where the fold starts, if not on the first line of `@fold` |

`@fold.start` is for functions with something above their name, such as a decorator:

```tsq,java
(method_declaration
  name: (_) @fold.start
  body: (_) @fold)
```

A name that starts with `_` can be used in conditions. Any other name is an error.

Capture everything that is worth folding, however small. Nelix does the rest:

- What is on one line is left out.
- If several parts start on the same line, the longest one folds.
- A last line that only closes the part, such as `}` or `end`, stays on the screen.
- If the first line is only a `{`, the line above it stays on the screen instead.

## Keep it fast

The query runs each time the screen is drawn, for the lines you see. Some patterns
make Tree-sitter search the whole file each time. Avoid those that begin with a wildcard,
such as `(_ body: (_) @fold)`, and those for several parts in a row, such as
`(comment)+`.

## Test it

`cargo xtask query-check <language>` checks that the query fits the grammar. Then open a file,
press `zF` and look at what is left. `nelix-core/tests/folds.rs` has an example for each
language. Add one for yours.
