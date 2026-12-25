# Injection queries

`injections.scm` says where another language is inside this one, such as JavaScript in
HTML or SQL in a string. There, Nelix uses the colors, indentation, text objects and
comments of the inner language.

If the language is always the same, set it:

```tsq,html
((script_element
  (raw_text) @injection.content)
  (#set! injection.language "javascript"))
```

If the code says which one it is, capture that. This is for code blocks in Markdown:

```tsq,markdown
(fenced_code_block
  (info_string (language) @injection.language)
  (code_fence_content) @injection.content)
```

Every language should have this one. It gives words such as `TODO` and web addresses in
comments a color:

```tsq,rust
([(line_comment) (block_comment)] @injection.content
  (#set! injection.language "comment"))
```

## Captures

| Capture | What it marks |
| --- | --- |
| `@injection.content` | The text in the other language |
| `@injection.language` | The name of that language. It is compared with `injection-regex` in [`languages.toml`](../languages.md#languages) |
| `@injection.filename` | The name of a file, which decides the language |
| `@injection.shebang` | A line such as `#!/bin/sh`, which decides the language |

The last two are an addition. Other programs that use Tree-sitter may not know them.

## Properties

Add these with `#set!`:

| Property | What it does |
| --- | --- |
| `injection.language` | Sets the language |
| `injection.combined` | Reads all matches in the file as one text. Use it for templates, where the parts belong together |
| `injection.include-children` | Includes the text of the parts inside the content. Without it, that text is left out |
| `injection.include-unnamed-children` | The same, but only for parts without a name, such as punctuation |

## Test it

Put the cursor in the inner language and run `:tree-sitter-layers`. It lists the
languages at that place.
