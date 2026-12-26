# Add a language

A language in Nelix is an entry in `languages.toml`, a grammar, and a few query
files that say what the parts of the code mean. You don't need Rust for it, but you do need
to [build Nelix from source](../building-from-source.md).

## 1. Describe the language

Add it to `languages.toml` in the Nelix source, in the way that similar languages are
there:

```toml
[[language]]
name = "mylang"
scope = "source.mylang"
file-types = ["mylang", "myl"]
comment-tokens = "#"
indent = { tab-width = 2, unit = "  " }
language-servers = ["mylang-server"]

[[grammar]]
name = "mylang"
source = { git = "https://github.com/example/tree-sitter-mylang", rev = "a250c4582510ff34767ec3b7dcdd3c24e8c8aa68" }
```

If its language server isn't in the file yet, add that too. [languages.toml](../languages.md)
explains every key.

`rev` must be a full commit hash. While you work on a grammar yourself, you can use
`source = { path = "/path/to/tree-sitter-mylang" }` instead.

## 2. Get the grammar

```sh
cargo run -- --grammar fetch
cargo run -- --grammar build
```

A grammar is code that runs inside the editor. Take one that is maintained, and look at
its `scanner.c` if it has one.

If a scanner has a mistake that can crash the editor, report it to the authors of the grammar.
Until they fix it, Nelix can carry a patch: add it to `nelix-loader/grammar-patches`, and list
it with the revision it is for in `nelix-loader/src/grammar/patches.rs`.

## 3. Write the queries

Make a folder `runtime/queries/mylang`. Only the first file is required.

| File | What it does |
| --- | --- |
| [`highlights.scm`](./highlights.md) | Colors |
| [`injections.scm`](./injection.md) | Other languages inside this one, such as CSS in HTML |
| [`indents.scm`](./indent.md) | Indentation of new lines |
| [`textobjects.scm`](./textobject.md) | Selecting and moving by function, argument and so on |
| [`folds.scm`](./folds.md) | What can fold |
| [`tags.scm`](./tags.md) | The list of functions and types without a language server |
| [`rainbows.scm`](./rainbow_bracket_queries.md) | Colors for each level of brackets |
| [`locals.scm`](./locals.md) | Colors for parameters and local variables wherever they are used |

A query describes a piece of the syntax tree and gives names to its parts. If this is
new to you, read [Tree-sitter's introduction](https://tree-sitter.github.io/tree-sitter/using-parsers/queries/1-syntax.html).
Then open a file in your language and use these:

| Command | What it shows |
| --- | --- |
| `:tree-sitter-subtree` | The syntax tree of the selection |
| `:tree-sitter-highlight-name` | The scope under the cursor |
| `:tree-sitter-layers` | The languages under the cursor |

If your language is much like another, start the file with a line that takes over its
queries. They must fit both grammars.

```text
; inherits: ecma
```

## 4. Check it

```sh
cargo xtask query-check mylang       # The queries fit the grammar
cargo xtask highlight-check mylang   # Colors, with the examples in tests/query
cargo xtask indent-check mylang      # Indentation, with the examples in tests/indent
cargo xtask docgen                   # Updates the table of languages in this book
```

Add an example file for the colors and the indentation. The pages about these say how.
Then open a pull request.

## If something goes wrong

- **Nelix doesn't find the queries.** Start it with `cargo run`, or set `NELIX_RUNTIME`
  to the `runtime` folder that you are working in.
- **There are errors after you switched branches.** Fetch and build the grammars again.
- **The grammar crashes Nelix.** Delete `runtime/grammars/mylang.so`, or `.dll` on
  Windows, and choose another version.
