<div class="hero">

# A terminal editor that is ready when you are

Nelix is a modal text editor. You select text first and see what you have, then
act on it. Language servers, a file tree, themes and a settings menu are built in,
so there is nothing to assemble before you can work.

<div class="actions">
<a class="button primary" href="install.html">Install Nelix</a>
<a class="button" href="first-hour.html">Your first hour</a>
</div>

<img src="images/editor.png" width="1094" height="628" alt="Nelix with a file tree on the left and a Rust file on the right. A function is folded, and every place where one name is used is selected.">

</div>

## Select, then act

In Nelix, an action always works on the selection, and moving the cursor is what
selects. To rename a variable in one line:

<ol class="keys-demo">
<li><kbd>x</kbd><samp><mark>let total = total + price * total_items;</mark></samp><p>Select the line.</p></li>
<li><kbd>s</kbd><samp>let <mark>total</mark> = <mark>total</mark> + price * total_items;</samp><p>Select every match in it: type <code>\btotal\b</code> and press Enter.</p></li>
<li><kbd>c</kbd><samp>let sum<mark><b> </b></mark>= sum<mark><b> </b></mark>+ price * total_items;</samp><p>Change them all at once: type <code>sum</code>.</p></li>
</ol>

You see each step before you take the next one. If a selection is wrong, you notice
before anything has changed.

## What is built in

<div class="feature">
<div>

### Languages set up for you

Open a Python, Rust or TypeScript file and Nelix offers to install its language
server, linter and formatter. It does this for
[15 common languages](language-setup.md), and colors
[hundreds more](supported-languages.md).

</div>
<img src="images/languages.png" width="1094" height="548" loading="lazy" alt="The Languages page of the settings menu, with a list of languages that are on or off and the tools each one uses.">
</div>

<div class="feature">
<div>

### Every setting in a menu

Press `Space ,` to change any [setting](configuration.md), theme or key. You see the
effect while you choose. The config file stays readable, with your comments in it.

</div>
<img src="images/settings.png" width="1094" height="548" loading="lazy" alt="The settings menu, with a search for the word cursor and the settings that match it.">
</div>

<div class="feature">
<div>

### Find anything by typing

Search for [files, text and symbols](finding-things.md) in the whole project, with a
preview of each result.

</div>
<img src="images/search.png" width="1094" height="548" loading="lazy" alt="A search through a project, with the matching lines on the left and a preview of the selected file on the right.">
</div>

There is also a [file tree](file-tree.md), [folding](folding.md), and files that
[follow what other programs do to them](outside-changes.md) without losing your
changes.

## Install it

On Linux and macOS:

```sh
curl -fsSL https://github.com/MorneVenter/nelix/releases/latest/download/install.sh | sh
```

On Windows:

```sh
winget install MorneVenter.Nelix
```

These work from the first release on. Until then,
[build Nelix from source](building-from-source.md). For Homebrew, Debian and
others, see [all ways to install it](install.md).

Then start it with `nlx`. If you are new to modal editors, spend
[your first hour](first-hour.md) with the guide. If you aren't, read what is
different [from Vim](from-vim.md) or [from Helix](from-helix.md).

## Free and open

Nelix is licensed under the
[Mozilla Public License 2.0](https://github.com/MorneVenter/nelix/blob/master/LICENSE).
It is an independent project derived from
[Helix](https://github.com/helix-editor/helix), and isn't affiliated with it.
