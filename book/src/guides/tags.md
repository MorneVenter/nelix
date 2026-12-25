# Tag queries

`tags.scm` says where functions, types and other symbols are defined. Nelix uses it for
`Space s` and `Space S` when there is no language server.

```tsq,python
(function_definition
  name: (identifier) @name) @definition.function

(class_definition
  name: (identifier) @name) @definition.class
```

`@definition.<kind>` marks the whole definition, and `@name` inside it the name to show. The
kind is one of these:

`class`, `constant`, `enum`, `field`, `function`, `interface`, `macro`, `module`,
`section`, `struct`, `type`

Nelix ignores other kinds, so choose the closest one. You may see `@reference.call` and the
like in files from other projects. Nelix doesn't use these.

## Test it

`cargo xtask query-check <language>` checks that the query fits the grammar. Then open a file
and press `Space s`. Turn off the language server first, with `:lsp-stop`, or you see its
symbols instead.
