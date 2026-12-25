# Debug a program

Nelix can run a program step by step through a debug adapter. This works, but it is
less finished than the rest of the editor: there is no window for variables that stays
open, and you install the adapter yourself.

## Set it up

Install the adapter for your language, and check that Nelix finds it with
`nlx --health rust`.

| Language | Adapter |
| --- | --- |
| Rust, C, C++, Zig, Odin, C3 | [`lldb-dap`](https://github.com/llvm/llvm-project/tree/main/lldb/tools/lldb-dap), part of LLVM |
| Go | [`dlv`](https://github.com/go-delve/delve) |
| C# | [`netcoredbg`](https://github.com/Samsung/netcoredbg) |
| JavaScript, TypeScript | [`js-debug`](https://github.com/microsoft/vscode-js-debug) |

For another language, add a [`debugger`](./languages.md#debuggers) to `languages.toml`.

## Use it

1. Build your program with debug information.
2. Press `Space G b` on a line where the program should stop, or click beside the
   line number.
3. Press `Space G l` and choose how to start. Nelix asks for the path of the program.
4. When it stops, the line is marked. Go on from there:

| Keys | What it does |
| --- | --- |
| `Space G n` | Run this line |
| `Space G i`, `Space G o` | Step into a function, or out of it |
| `Space G c` | Continue to the next breakpoint |
| `Space G v` | Show the variables |
| `Space G t` | Stop debugging |

`:debug-eval` shows the value of an expression. [All debugging
keys](./keymap.md#debugging) are on the Keys page.
