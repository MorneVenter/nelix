# Start options

`nlx` followed by the names of files opens them. Without a file, Nelix starts empty,
and with a folder it lets you pick a file from that folder.

| Type | To |
| --- | --- |
| `nlx notes.txt` | Open a file. It is created when you save it |
| `nlx main.rs:42` | Open a file at line 42 |
| `nlx main.rs:42:7` | Open it at line 42, column 7 |
| `nlx --vsplit a.txt b.txt` | Open two files side by side |
| `git diff \| nlx` | Read and edit what another program prints |
| `nlx --health rust` | See what works for a language |

These are all the options:

{{#include ./generated/usage.md}}
