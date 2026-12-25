# What we aim for

Nelix is a text editor for the terminal that works well straight after install. This
page helps to decide what belongs in it. The [roadmap](../ROADMAP.md) says what comes
next.

## What Nelix is

- **Ready to use.** Features are built in and have a good default. Nobody should need a
  long configuration file, or a list of plugins, before they can work.
- **Select first, then act.** You see what a command will change before it does. This is
  the core of the editor, and it isn't configurable.
- **At home in a terminal.** It works over SSH, on a server and on a small computer, and
  on Linux, macOS and Windows alike.
- **Fast.** Typing never waits for anything. We [measure it](performance.md).
- **Safe with your work.** It doesn't overwrite, delete or run anything without asking.

## How we decide

- **Good defaults before settings.** Add a setting only if people have a real reason to
  differ. If most people would change a default, change it for them.
- **Consistent keys before short ones.** Keys that are easy to remember are worth more
  than one key press less.
- **Whole projects, not single files.** Finding files, moving through code and working
  with language servers are part of the editor.
- **Anything you come across while coding.** That includes a very large file, one very
  long line, and old text encodings. It doesn't include every special case.
- **Code that is easy to read.** Speed or correctness sometimes matters more. Then a
  comment says why.

## What Nelix isn't

Nelix doesn't try to suit everyone. There are many good editors, and it is fine if
another one fits better. Turning down a feature is a normal outcome, and says nothing
about how good the idea is.
