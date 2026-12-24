---
name: run-nelix
description: Build Nelix and drive the real editor in tmux to see a change working - send keys, read the screen, check logs and saved files. Use to run, try, demo or debug Nelix interactively, or to confirm a change outside the test suite.
---

# Run Nelix

Nelix needs a terminal, so run it in a detached tmux session. Use a scratch file and config, so the user's own settings and files aren't touched.

## Start

From the repository root:

```sh
NELIX_DISABLE_AUTO_GRAMMAR_BUILD=1 cargo build     # leave the variable out if you need highlighting

dir=$(mktemp -d); echo "$dir"
printf 'one two\nthree\n' > "$dir/a.txt"
printf '[editor.lsp]\nenable = false\n' > "$dir/config.toml"

tmux -L nelix new-session -d -s nlx -x 100 -y 30 \
  "NELIX_RUNTIME=$PWD/runtime target/debug/nlx -v --config $dir/config.toml --log $dir/nlx.log $dir/a.txt"
sleep 2
tmux -L nelix capture-pane -p -t nlx
```

`NELIX_RUNTIME` is needed because only `cargo run` finds the repository's `runtime` directory by itself; without it there are no themes, queries or grammars. `-L nelix` keeps this apart from any tmux the user is running. If your shell doesn't keep variables between calls, use the printed path.

## Drive

```sh
tmux -L nelix send-keys -t nlx -l 'wd'       # -l sends the characters as typed
tmux -L nelix send-keys -t nlx Escape        # named keys: Escape, Enter, Tab, C-w, M-o
tmux -L nelix send-keys -t nlx -l ':w'
tmux -L nelix send-keys -t nlx Enter
sleep 0.5
tmux -L nelix capture-pane -p -t nlx         # add -e to include colors
```

- Send `Escape` in a call of its own and wait briefly. An escape followed at once by a key is read as Alt plus that key.
- Capture the screen after each step instead of sending a long sequence blind. The status line shows mode, selections and position, with messages below it.
- Check saved files with `cat`, and use `resize-window -x 40 -y 10` to test a small terminal.

## When it goes wrong

- Blank or closed session: run the same command with `; cat` after it inside the quotes, so the error stays on screen.
- Read `$dir/nlx.log`. Use `-vv` or `-vvv` for more detail.
- No highlighting: `NELIX_RUNTIME=$PWD/runtime target/debug/nlx --health <language>` shows whether the grammar and queries were found.
- To test a language server, leave `enable = false` out of the config. Servers start only in a trusted workspace; answer the prompt or run `:workspace-trust`, and only for files you made.

## Stop

```sh
tmux -L nelix kill-server
```

Trying it by hand doesn't replace an integration test.
