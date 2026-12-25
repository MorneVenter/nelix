"""Starts an installed Nelix in a terminal and uses it like a person would.

Usage: try-package.py <version> <commit> <command>...

The command starts nlx. Everything runs in a pseudo terminal, so that this works for a command
that enters a container too. On Windows it needs the pywinpty package.
"""

import os
import queue
import re
import shutil
import sys
import threading
import time
from pathlib import Path

TIMEOUT = 30


class Terminal:
    """A program in a pseudo terminal of 80 by 24."""

    def __init__(self, command):
        if os.name == "nt":
            from winpty import PtyProcess

            process = PtyProcess.spawn(command, dimensions=(24, 80))
            self.read = lambda: process.read(65536)
            self.write = process.write
            self.wait = process.wait
        else:
            import fcntl
            import pty
            import struct
            import termios

            pid, terminal = pty.fork()
            if pid == 0:
                try:
                    os.environ["TERM"] = "xterm-256color"
                    os.execvp(command[0], command)
                finally:
                    os._exit(127)
            fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
            self.read = lambda: os.read(terminal, 65536).decode(errors="replace")
            self.write = lambda text: os.write(terminal, text.encode())
            self.wait = lambda: os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])

        self.output = ""
        self.seen = 0
        self.pieces = queue.Queue()
        threading.Thread(target=self._read_all, daemon=True).start()

    def _read_all(self):
        # The end of the output is an error on some platforms.
        try:
            while piece := self.read():
                self.pieces.put(piece)
        except (EOFError, OSError):
            pass
        self.pieces.put(None)

    def expect(self, text=None):
        """Waits until the text is printed after what was expected before, or without a text until
        the program ends."""
        deadline = time.monotonic() + TIMEOUT
        while text is None or (found := self.output.find(text, self.seen)) < 0:
            try:
                piece = self.pieces.get(timeout=max(0, deadline - time.monotonic()))
            except queue.Empty:
                self.fail(f"waited {TIMEOUT} s for {text or 'the end'}")
            if piece is None:
                if text is None:
                    return
                self.fail(f"it ended before it printed {text!r}")
            self.output += piece
        self.seen = found + len(text)

    def fail(self, reason):
        sys.exit(f"Failed: {reason}. The output was:\n{self.output!r}")


def run(command, *expected):
    terminal = Terminal(command)
    terminal.expect()
    code = terminal.wait()
    # Leave out colors and other control sequences.
    output = re.sub(r"\x1b(\][^\x07\x1b]*(\x07|\x1b\\)|\[[0-9;?]*[A-Za-z])", "", terminal.output)
    if code:
        terminal.fail(f"{command} exited with {code}")
    for text in expected:
        if text not in output:
            terminal.fail(f"{command} did not print {text!r}")


def main():
    version, commit, *command = sys.argv[1:]
    command[0] = shutil.which(command[0]) or sys.exit(f"Failed: there is no {command[0]}")

    run([*command, "--version"], f"{version} ({commit[:8]})")
    # These come from the runtime directory, and the parser is a library that must load.
    run([*command, "--health", "rust"], "Tree-sitter parser: ✓", "Highlight queries: ✓")

    file = Path("try-package.txt").resolve()
    file.write_text("line\n", newline="\n")
    editor = Terminal([*command, str(file)])
    # The editor only draws what changed, so wait for the mode, which changes as a whole.
    editor.expect("NOR")
    editor.write("i")
    editor.expect("INS")
    editor.write("typed ")
    editor.write("\x1b")
    editor.expect("NOR")
    editor.write(":wq\r")
    editor.expect()
    if code := editor.wait():
        editor.fail(f"the editor exited with {code}")
    if (text := file.read_text()) != "typed line\n":
        editor.fail(f"the file contains {text!r}")
    file.unlink()
    print("Nelix starts, finds its runtime files, and edits a file")


if __name__ == "__main__":
    main()
