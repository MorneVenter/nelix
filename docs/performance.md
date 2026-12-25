# Performance

How fast Nelix should be, how to measure it and where the time goes.

## Targets

On an ordinary laptop (decision D6 in the [roadmap](../ROADMAP.md)):

- A file opens in under 50 ms.
- 99% of key presses are drawn within 16 ms.
- A 200 MB file stays editable.

## Measuring

`cargo xtask bench` starts a real `nlx` in a pseudo-terminal, sends keys and
times the frames that come back. It runs on Linux only.

```sh
cargo build --release
cargo xtask bench target/release/nlx                  # measure one binary
cargo xtask bench target/release/nlx <baseline nlx>   # compare two
```

Comparing takes about a minute. If something looks much slower (1.5 times and
3 ms) it measures both up to five times more and keeps the best results, because
another program can slow a single run several times over. CI does this for every
pull request, against the commit it is based on.

| Measurement | What it is |
| --- | --- |
| Startup | From starting the process to the first frame, with a 10,000 line Rust file. Median. |
| Startup, until highlighted | The same, to the last frame of the first screen. |
| Scrolling and typing | From a key press to the frame it causes. 99th percentile. |
| Enter | The same for Enter, right after a letter is drawn, while its syntax tree isn't finished. |
| Memory | The most the process used. |
| 2,000 folds | Scrolling and typing in the same file with every function folded. |
| 200 MB file | A log file of plain text. |
| 1 MB line | A minified JavaScript file with a single line. |

Language servers are off, so their speed doesn't count.

## Results

2026-12-25, 4 cores of a 2.1 GHz Xeon server. This is slower than most laptops,
and shared, so single results vary by a third or more between runs. "Before" is
`master` before milestone 1.

| Measurement | Before | After milestone 1 |
| --- | ---: | ---: |
| Startup | 221 ms | 36 ms |
| Startup, until highlighted | 250 ms | 277 ms |
| Scrolling, by line | 3.7 ms | 2.7 ms |
| Scrolling, by half page | 3.5 ms | 2.8 ms |
| Typing | 51 ms | 10 ms |
| Enter | not measured | 8 ms |
| Memory | 34 MB | 52 MB |
| 200 MB file, opening | 374 ms | 297 ms |
| 200 MB file, scrolling | 2.9 ms | 1.9 ms |
| 200 MB file, typing | 2.6 ms | 1.8 ms |
| 200 MB file, memory | 431 MB | 433 MB |
| 1 MB line, opening | 1739 ms | 35 ms |
| 1 MB line, moving at its start | 1003 ms | 4 ms |
| 1 MB line, typing at its start | 2280 ms | 12 ms |
| 1 MB line, moving at its end | 1730 ms | 8 ms |
| 1 MB line, typing at its end | 1917 ms | 13 ms |

The long line varies most: before the milestone, some runs took 0.1 to 0.8
seconds for the same steps.

Milestone 2 added folding, which has little effect on the other measurements:

| Measurement | Result |
| --- | ---: |
| 2,000 folds, scrolling by line | 3.0 ms |
| 2,000 folds, scrolling by half page | 2.0 ms |
| 2,000 folds, typing | 11 ms |

## What was slow

- **Startup** was three quarters building the first syntax tree on the main
  thread, half of it compiling queries. Documents are now parsed in the
  background, so the first frame can appear without colors.
- **Typing** in a large file was almost entirely updating the syntax tree before
  drawing. Drawing now waits at most 8 ms for the new tree, then uses the last
  one with its positions moved.
- **Enter** computes the indentation from the exact syntax tree, so it had to wait
  for it. Most of an update was searching the whole file for embedded languages.
  Only what an edit changed is searched now, which takes 3 ms instead of 21.
- **Long lines** were laid out and highlighted from their start, however far to
  the right the window was. Text outside the window is now skipped. Freeing the
  old syntax tree of such a line took 25 to 40 ms during a key press, and now
  happens on the parser's thread.
- **Git** information was looked up by opening the repository twice for each
  file. Open repositories are now kept.

- **Fold queries** run for each frame, to mark the lines that can fold. Patterns for
  several neighboring nodes or with a wildcard at their root made tree-sitter
  visit every node of the file, which took 33 ms in a 1 MB one. The bundled
  queries don't use them, and `book/src/guides/folds.md` warns about them.

## Known limits

- The colors of a large file can appear slightly later than before. Most of that
  time is compiling the queries of its language, about 90 ms for Rust, which
  happens once for each language.
- An open document uses more memory than before, and how much varies between runs.
  Most of the extra is freed memory that the C library keeps for each thread.
  Limiting that makes long lines slower.
- Typing at the end of a 1 MB line can miss the 16 ms target: on GitHub's runner it
  took 27 ms.
- Commands that need the exact syntax tree still wait for it, for up to a second.
  Enter is one of them. Usually the tree is ready within a few milliseconds, but
  some mistakes outside any function, such as `fnx` for `fn`, make tree-sitter take
  0.2 to 0.9 seconds in a 10,000 line file.
- Rainbow brackets, which are off by default, take 30 to 50 ms for each frame in the
  middle of a block of 20,000 lines.
- Opening a 200 MB file takes longer than 50 ms, because all of it is read
  first.
