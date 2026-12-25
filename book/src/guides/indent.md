# Indent queries

`indents.scm` says how far to indent a new line. A language without one copies the
indentation of the line above.

This is enough for many languages with braces:

```tsq,rust
[
  (block)
  (arguments)
  (parameters)
] @indent

["}" ")"] @outdent
```

## How it works

**A line gets one level of indentation for each `@indent` part that it is in.** A part
begins to count on the line after its first one. A line that starts with an `@outdent`
gets a level less.

```rust
fn shout(things: Vec<Thing>) {      // 0  The block starts here
    things.iter().for_each(         // 1  In the block
        print,                      // 2  In the block and in the arguments
    );                              // 1  In both, but `)` takes one away
}                                   // 0  In the block, but `}` takes one away
```

**Parts that start on the same line count once.** Here two blocks and a list of arguments
start on the first line, and the second line is still only one level in:

```rust
things.filter(|thing| {
    thing.is_loud()
})
```

This is also why the lines of a chain of calls line up, although each call is inside the next
one:

```rust
let loud = things
    .iter()
    .filter(is_loud);
```

## Captures

| Capture | What it does |
| --- | --- |
| `@indent` | Indents the lines after the first one of this part |
| `@outdent` | Takes a level away from the line that starts with this |
| `@indent.always`, `@outdent.always` | The same, but [each one counts](#count-each-one), also on the same line |
| `@extend` | Makes the part go on [as long as lines are indented](#languages-without-braces) |
| `@extend.prevent-once` | Stops that for the closest part around it |
| `@align` with `@anchor` | [Lines up](#line-up-with-something) with the anchor |
| `@opaque` | Leaves the lines in this part alone, such as those of a string or block comment |

If something is both `@indent` and `@outdent`, it doesn't count.

## Languages without braces

In Python, nothing marks the end of a function. While you type, a new line comes after the
function as far as the grammar knows. `@extend` makes the part go on to the end of the line,
and over all lines below that are indented further:

```tsq,python
[
  (function_definition)
  (class_definition)
] @indent @extend
```

After `return`, the function is over, and the next line shouldn't be in it.
`@extend.prevent-once` says so:

```tsq,python
(return_statement) @extend.prevent-once
```

## Bodies without braces

In C, the body of an `if` can be a single line without braces:

```c
if (ready)
    start();
```

Here the line to indent is the first line of the part itself. Set `scope` to `header` to
count from the line of the `if` instead. The condition leaves out bodies with braces, which
are indented already:

```tsq,c
(if_statement
  consequence: (_) @indent
  (#not-kind-eq? @indent "compound_statement")
  (#set! "scope" "header"))
```

Write a pattern of its own for `else` and for `do … while`, so that these words aren't indented
with the body.

## Count each one

In YAML, an item of a list and the map in it start on the same line, and both should count:

```yaml
- name: build
  steps:
    - run: make
```

`@indent.always` counts each one, however many start on the line:

```tsq,yaml
((block_sequence_item) @item @indent.always @extend
  (#not-one-line? @item))
```

## Line up with something

This puts the lines of a list of arguments below the first argument, instead of one level in:

```tsq,c
(argument_list
  . (_) @anchor) @align
```

Each pattern with `@align` needs one `@anchor`. Indents inside it are added to that.

## Conditions

| Condition | True if |
| --- | --- |
| `#eq?` | The text is equal to a string, or to that of another capture |
| `#match?` | The text matches a regular expression |
| `#any-of?` | The text is one of these strings |
| `#same-line?` | Two captures start on the same line |
| `#one-line?` | The capture is on one line |
| `#not-kind-eq?` | The capture isn't this kind of part |

The first five have an opposite that starts with `#not-`, such as `#not-eq?`.

## Test it

Nelix normally compares with the lines above and corrects for how the file is really
indented. That hides mistakes in a query. Turn it off while you test:

```text
:set indent-heuristic tree-sitter
```

`cargo xtask indent-check <language>` checks the example in `tests/indent/<language>.<ext>`. It
indents each line, and also acts as if you press Enter after each.

A caret says what to expect after a line if the next line doesn't show it. The caret is where Enter
is pressed. The number is how far the new line is indented, with a tab as 4:

```yaml
top:
  bazi:
    why: because
#               ^ 4
  quux:
```

With `eof`, the file ends after that line, as when you are typing the last function:

```rust
fn shout() {
//          ^ 4 eof
```
