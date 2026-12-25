# Locals queries

`locals.scm` lets a variable keep its color wherever it is used. Without it, a
parameter has the color of a parameter only where it is defined, because `highlights.scm`
can't see the difference later on.

This is all of it for a small language:

```tsq,rust
; 1. Where names are valid
[
  (function_item)
  (closure_expression)
  (block)
] @local.scope

; 2. Where a name is defined, and which scope it gets
(parameter
  pattern: (identifier) @local.definition.variable.parameter)

; 3. Where a name may be used
(identifier) @local.reference
```

For each reference, Nelix looks for a definition with the same text, in the innermost
scope first. If it finds one, the reference gets the scope after `@local.definition.`,
here `variable.parameter`. Otherwise it keeps the color from `highlights.scm`.

| Capture | What it marks |
| --- | --- |
| `@local.scope` | A part in which definitions are valid, such as a function or block |
| `@local.definition.<scope>` | The name in a definition. Any [scope](../theme-scopes.md) can follow |
| `@local.reference` | A name that may refer to a definition |

## Leave names out

Some names look like variables and aren't, such as the name of an argument in
`draw(color=red)`. Give these any other capture, below the pattern for references. It is
usual to start it with `_`:

```tsq,python
(identifier) @local.reference

(keyword_argument
  name: (identifier) @_name)
```

This only stops the lookup. It doesn't change the color from `highlights.scm`.
