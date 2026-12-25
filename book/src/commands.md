# Commands

There are two kinds. `:` commands are typed, and can take arguments. The other
commands are bound to keys.

`Space ?` searches both, and shows their keys.

## `:` commands {#typable-commands}

Press `:`, type the name or a part of it, and press Enter. `Tab` goes through the
matches, and a window explains the selected one. The [command
line](./command-line.md) page explains quotes, flags and expansions.

Many commands have an alias, such as `:w` for `:write`. An `!` at the end makes a
command go ahead even if that loses something.

{{#include ./generated/typable-cmd.md}}

## Commands for keys {#static-commands}

Use these names to [change keys](./key-bindings.md). The keys are the defaults, for
each mode. Select mode is mentioned only where it differs from normal mode.

{{#include ./generated/static-cmd.md}}
