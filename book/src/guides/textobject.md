# Text object queries

`textobjects.scm` says what a function, an argument and so on are in this language. It is
used to [select](../editing.md#text-objects) them, as in `mif`, and to go to the next
one, as in `]f`.

```tsq,rust
(function_item
  body: (_) @function.inside) @function.around

(parameters
  ((_) @parameter.inside . ","? @parameter.around) @parameter.around)

(line_comment) @comment.inside
(line_comment)+ @comment.around
```

Each object has a part inside and a part around it. If several captures in one match have
the same name, the object goes from the first to the last. The arguments above use that to
include the comma.

| Object | Keys | Captures |
| --- | --- | --- |
| Function | `f` | `@function.inside`, `@function.around` |
| Type, such as a class or struct | `t` | `@class.inside`, `@class.around` |
| Argument or parameter | `a` | `@parameter.inside`, `@parameter.around` |
| Comment | `c` | `@comment.inside`, `@comment.around` |
| Test | `T` | `@test.inside`, `@test.around` |
| Entry, such as an item of a list | `e` | `@entry.inside`, `@entry.around` |
| Element in HTML or XML | `x` | `@xml-element.inside`, `@xml-element.around` |

`]f` and the like go to what is around the object. If that isn't a good place to go, add
`@function.movement` for it. The same works for the other objects.

## Test it

`cargo xtask query-check <language>` checks that the query fits the grammar. Then try `mif`,
`maf` and `]f` in a file.
