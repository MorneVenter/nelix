```text
USAGE:
    nlx [FLAGS] [files]...

ARGS:
    <files>...    Files to open, each with an optional position: file[:row[:col]]

FLAGS:
    -h, --help                     Print help information
    --strict                       Fail if one grammar can't be fetched or built, instead of going on
    --tutor                        Open the tutorial
    --health [CATEGORY]            Check for potential errors in editor setup
                                   CATEGORY can be a language or one of 'clipboard', 'languages',
                                   'all-languages' or 'all'. 'languages' is filtered according to
                                   user config, 'all-languages' and 'all' are not. If not specified,
                                   the default is the same as 'all', but with languages filtering.
    -g, --grammar {fetch|build}    Fetch or build the tree-sitter grammars listed in languages.toml
    -c, --config <file>            Use another configuration file
    -v                             Log more. Repeat it up to 3 times for more detail
    --log <file>                   Log to another file
                                   (default file: ~/.cache/nelix/nelix.log)
    -V, --version                  Print version information
    --vsplit                       Open the given files side by side
    --hsplit                       Open the given files above each other
    -w, --working-dir <path>       Start in another directory
    +[N]                           Open the first given file at line number N, or at the last line
                                   without a number
```
