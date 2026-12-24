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
3 ms) it measures both up to twice more and keeps the best results, because
another program can slow a single run several times over. CI does this for every
pull request, against the commit it is based on.

| Measurement | What it is |
| --- | --- |
| Startup | From starting the process to the first frame, with a 10,000 line Rust file. Median. |
| Startup, until highlighted | The same, to the last frame of the first screen. |
| Scrolling and typing | From a key press to the frame it causes. 99th percentile. |
| Enter | The same for Enter, right after a letter is drawn, while its syntax tree isn't finished. |
| Memory | The most the process used. |
| 200 MB file | A log file of plain text. |
| 1 MB line | A minified JavaScript file with a single line. |

Language servers are off, so their speed doesn't count.

## Results

2026-12-24, 4 cores of a 2.1 GHz Xeon server. This is slower than most laptops,
and shared, so single results vary by a third or more between runs. "Before" is
`master` before milestone 1.

| Measurement | Before | After milestone 1 |
| --- | ---: | ---: |
| Startup | 221 ms | 38 ms |
| Startup, until highlighted | 250 ms | 286 ms |
| Scrolling, by line | 3.7 ms | 2.9 ms |
| Scrolling, by half page | 3.5 ms | 3.1 ms |
| Typing | 51 ms | 11 ms |
| Memory | 34 MB | 43 MB |
| 200 MB file, opening | 374 ms | 394 ms |
| 200 MB file, scrolling | 2.9 ms | 2.3 ms |
| 200 MB file, typing | 2.6 ms | 2.3 ms |
| 200 MB file, memory | 431 MB | 433 MB |
| 1 MB line, opening | 1739 ms | 50 ms |
| 1 MB line, moving at its start | 1003 ms | 5 ms |
| 1 MB line, typing at its start | 2280 ms | 61 ms |
| 1 MB line, moving at its end | 1730 ms | 37 ms |
| 1 MB line, typing at its end | 1917 ms | 135 ms |

The long line varies most: before the milestone, some runs took 0.1 to 0.8
seconds for the same steps.

## What was slow

- **Startup** was three quarters building the first syntax tree on the main
  thread, half of it compiling queries. Documents are now parsed in the
  background, so the first frame can appear without colors.
- **Typing** in a large file was almost entirely updating the syntax tree before
  drawing. Drawing now waits at most 8 ms for the new tree, then uses the last
  one with its positions moved.
- **Long lines** were laid out and highlighted from their start, however far to
  the right the window was. Text outside the window is now skipped.
- **Git** information was looked up by opening the repository twice for each
  file. Open repositories are now kept.

## Known limits

- The colors of a large file appear slightly later than before, and an open
  document uses more memory, because an older tree is kept while a new one is
  made.
- Commands that need the exact syntax tree still wait for it, for up to a second.
  Enter is one of them, because it computes the indentation: right after another
  key it took 69 ms in a 10,000 line file.
- Typing in a 1 MB line misses the 16 ms target.
- Opening a 200 MB file takes longer than 50 ms, because all of it is read
  first.
