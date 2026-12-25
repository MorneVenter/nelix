# Highlight queries

`highlights.scm` gives a scope to each part of the code, and the theme gives a color to
each scope. The file is in `runtime/queries/<language>/`.

```tsq,rust
(line_comment) @comment.line
(call_expression function: (identifier) @function)
["if" "else"] @keyword.control.conditional
```

## Choose a scope

[Theme scopes](../theme-scopes.md) lists them all. Take the most specific one that
fits. A method that is called is `@function.method`, and a field is
`@variable.other.member`. Don't make up new ones, because no theme has a color for
them.

If the grammar doesn't tell two things apart, the way they are written often does:

```tsq,rust
((identifier) @constant
  (#match? @constant "^[A-Z][A-Z_]*$"))
```

## When two patterns match

1. **On the same text, the last one in the file wins.** Put general patterns first and
   exceptions below.
2. **On nested parts, the inner one wins**, wherever it is in the file.

Because of the second rule, give the scope to the smallest part you mean. If you
give `@function` to a whole call, the name in it still gets the color of `(identifier)
@variable`. Give it to the name instead.

## Test it

Add an example to `tests/query/highlights/<language>/`. A comment with a caret says
which scope is expected above the caret:

```rust
let total = 1;
//  ^ @variable
```

`cargo xtask highlight-check <language>` compares it with what Nelix does. To see the
scopes of any file, run `cargo xtask highlight-check --dump <language> <file>`.
