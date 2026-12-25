# Build from source

You need:

- [Rust](https://rustup.rs), installed with `rustup`. It picks the right version by
  itself.
- [Git](https://git-scm.com)
- A C and C++ compiler, such as GCC, Clang or the
  [Visual Studio build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

## Build and install

1. Get the source, and keep it. Nelix uses the `runtime` folder in it.

   ```sh
   git clone https://github.com/MorneVenter/nelix
   cd nelix
   ```

2. Build Nelix. This takes a while the first time, because it also downloads and
   builds the grammars of about 300 languages.

   ```sh
   cargo install --path nelix-term --locked
   ```

   This puts `nlx` in `~/.cargo/bin`, or `%USERPROFILE%\.cargo\bin` on Windows.

3. Tell Nelix where the `runtime` folder is. It has the themes, the grammars and the
   tutorial. In the `nelix` folder, run the command for your system:

   ```sh
   # Linux and macOS
   mkdir -p ~/.config/nelix
   ln -s "$PWD/runtime" ~/.config/nelix/runtime
   ```

   ```powershell
   # Windows, in PowerShell
   New-Item -ItemType Directory -Force "$Env:AppData\nelix"
   New-Item -ItemType Junction -Target "$PWD\runtime" -Path "$Env:AppData\nelix\runtime"
   ```

4. Check the result:

   ```sh
   nlx --health
   ```

To update, run `git pull` in that folder and repeat step 2.

On a system that uses musl instead of glibc, such as Alpine Linux, set this variable
before you build. Without it, Nelix can't load the grammars.

```sh
export RUSTFLAGS="-C target-feature=-crt-static"
```

For a build that is a little faster on your own computer, but may not start on
another one:

```sh
cargo install --profile opt --config 'build.rustflags=["-C", "target-cpu=native"]' \
  --path nelix-term --locked
```

## Grammars

To build Nelix without grammars, set `NELIX_DISABLE_AUTO_GRAMMAR_BUILD=1`. You can
get them later. These commands put them in the `runtime` folder of your config
directory:

```sh
nlx --grammar fetch
nlx --grammar build
```

To build only some of them, see
[choosing grammars](./languages.md#choosing-grammars).

## Where Nelix looks for its runtime files

It looks for each file in these folders, in this order, and uses the first one it
finds:

1. `runtime` in the source folder, only when started with `cargo run`
2. `runtime` in your [config directory](./configuration.md#config-files)
3. The folder in the environment variable `NELIX_RUNTIME`
4. The folder that `NELIX_DEFAULT_RUNTIME` named when Nelix was built
5. `runtime` beside the `nlx` program

`nlx --health` lists them.

## Add Nelix to the application menu

On Linux, copy the shortcut and the icon from the source folder:

```sh
mkdir -p ~/.local/share/applications ~/.local/share/icons
cp contrib/Nelix.desktop ~/.local/share/applications
cp contrib/nelix.png ~/.local/share/icons
```

It opens Nelix in the default terminal. To use another one, such as Kitty, change
two lines in `Nelix.desktop`:

```ini
Exec=kitty nlx %F
Terminal=false
```

## Build a Debian package

If the package on the releases page needs a newer system than yours, build one that
fits:

```sh
cargo install cargo-deb
cargo deb -- --locked
```

The result is in `target/debian`. You can ignore the warning "Failed to find
dependency specification".

## If you make a package for others

Set `NELIX_DEFAULT_RUNTIME` to the folder where the runtime files will be. Users can
then add their own files without losing yours.

```sh
export NELIX_DEFAULT_RUNTIME=/usr/lib/nelix/runtime
cargo build --profile opt --locked
install -D target/opt/nlx "$BUILD_DIR/usr/bin/nlx"
mkdir -p "$BUILD_DIR/usr/lib/nelix"
cp -r runtime "$BUILD_DIR/usr/lib/nelix/"
```

`contrib/completion` has completions for Bash, Elvish, Fish, Nushell and Zsh.
