# Rainbow bracket queries

`rainbows.scm` says where the brackets are, and which parts of the code are a level
deeper. It is used if [`rainbow-brackets`](../editor.md#editor-section) is on.

```tsq,json
[
  (object)
  (array)
] @rainbow.scope

["{" "}" "[" "]"] @rainbow.bracket
```

| Capture | What it marks |
| --- | --- |
| `@rainbow.scope` | A part inside which brackets get the next color |
| `@rainbow.bracket` | A bracket. It must be directly in a `@rainbow.scope` |

To find the parts for `@rainbow.scope`, look in the `grammar.js` of the grammar for rules
with a bracket in them. Brackets are in quotes because the grammar has them as text and not
as a named part.

## Brackets with another meaning

`<` and `>` are usually also "less than" and "greater than". Capture them only where
they are brackets:

```tsq,rust
(type_arguments ["<" ">"] @rainbow.bracket) @rainbow.scope
```

## Brackets that are deeper down

In HTML, elements are inside each other, but the brackets are in the tags:

```text
(element         ; <a>link</a>
  (start_tag     ; <a>
    (tag_name))
  (text)
  (end_tag       ; </a>
    (tag_name)))
```

`(element)` must be the scope, and the `<` of a tag isn't directly in it. For this,
`rainbow.include-children` lets a scope apply to brackets at any depth in it:

```tsq,html
((element) @rainbow.scope
  (#set! rainbow.include-children))

["<" ">" "</"] @rainbow.bracket
```

Most languages don't need this.

## Test it

Turn it on with `:set rainbow-brackets true` and open a file.
