//! A description of every setting in the `[editor]` table: its name, the values it takes and
//! its help text.
//!
//! The settings reference in the book and the `:set-option`, `:toggle-option` and
//! `:get-option` commands use it. Nothing here repeats what [`Config`] already knows: defaults
//! are read from it, and the tests below fail if a field has no description or if the
//! described values differ from the ones it accepts.

use super::Config;
use anyhow::Context as _;
use serde_json::Value;

/// One setting of the `[editor]` table.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The path below `editor`, with dots between the parts, such as `search.smart-case`.
    pub name: &'static str,
    pub category: Category,
    pub kind: Kind,
    /// What the setting does, in Markdown and on one line.
    pub help: &'static str,
    /// How the default is chosen, in Markdown, if it depends on the computer.
    pub default_note: Option<&'static str>,
}

/// Where the settings menu shows a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Appearance,
    Editing,
    Files,
    Search,
    Interface,
    Languages,
    Advanced,
}

/// The values that a setting takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    /// A whole number. A missing limit means that it is beyond any useful value.
    Integer {
        min: Option<i64>,
        max: Option<u64>,
    },
    /// A single character.
    Char,
    Text,
    Choice(&'static [Choice]),
    List(&'static Kind),
    /// A table, with an example in TOML that has all of its keys.
    Table(&'static str),
    /// Either a simple value or a table, with an example of the table as in [`Kind::Table`].
    OrTable(&'static Kind, &'static str),
    /// A value that can also be left unset.
    Optional(&'static Kind),
}

/// One of the values of a [`Kind::Choice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    /// What the value does, in Markdown. Empty if that is clear from its name.
    pub help: &'static str,
    /// Whether this build of Nelix accepts the value.
    pub available: bool,
}

impl Setting {
    const fn new(name: &'static str, category: Category, kind: Kind, help: &'static str) -> Self {
        Self {
            name,
            category,
            kind,
            help,
            default_note: None,
        }
    }

    const fn with_default_note(self, note: &'static str) -> Self {
        Self {
            default_note: Some(note),
            ..self
        }
    }

    pub fn find(name: &str) -> Option<&'static Self> {
        SETTINGS.iter().find(|setting| setting.name == name)
    }

    /// The table the setting belongs to, such as `search`, or `None` for `[editor]` itself.
    pub fn section(&self) -> Option<&'static str> {
        self.name.split_once('.').map(|(section, _)| section)
    }
}

impl Kind {
    /// Reads a value as it is typed on the command line: text as it is, and anything else as
    /// JSON. This doesn't check limits or choices; [`Config::with_setting`] does.
    pub fn parse(&self, input: &str) -> serde_json::Result<Value> {
        match self {
            Self::Char | Self::Text | Self::Choice(_) => Ok(Value::String(input.to_owned())),
            Self::OrTable(simple, _) => input.parse().or_else(|_| simple.parse(input)),
            Self::Optional(kind) if input != "null" => kind.parse(input),
            Self::Bool
            | Self::Integer { .. }
            | Self::List(_)
            | Self::Table(_)
            | Self::Optional(_) => input.parse(),
        }
    }
}

impl Config {
    /// The value at a path such as `search.smart-case`, which can also be a whole table.
    pub fn setting(&self, name: &str) -> Option<Value> {
        self.to_json().pointer_mut(&pointer(name)).map(Value::take)
    }

    /// A copy of the config with the value at a path such as `search.smart-case` replaced.
    /// Fails if there is no such path or if it doesn't accept the value.
    pub fn with_setting(&self, name: &str, value: Value) -> anyhow::Result<Self> {
        let mut config = self.to_json();
        *config
            .pointer_mut(&pointer(name))
            .with_context(|| format!("Unknown key `{name}`"))? = value;
        Ok(serde_json::from_value(config)?)
    }

    fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("every config that can be loaded can be saved")
    }
}

/// The JSON pointer for a dotted path.
fn pointer(name: &str) -> String {
    format!("/{}", name.replace('.', "/"))
}

const COUNT: Kind = Kind::Integer {
    min: Some(0),
    max: None,
};
const COUNT_U8: Kind = Kind::Integer {
    min: Some(0),
    max: Some(u8::MAX as u64),
};
const POSITIVE_U8: Kind = Kind::Integer {
    min: Some(1),
    max: Some(u8::MAX as u64),
};
const COUNT_U16: Kind = Kind::Integer {
    min: Some(0),
    max: Some(u16::MAX as u64),
};

const UNICODE_LINES: &str = "only in builds with the `unicode-lines` feature";

const fn choice(value: &'static str, help: &'static str) -> Choice {
    choice_if(true, value, help)
}

const fn choice_if(available: bool, value: &'static str, help: &'static str) -> Choice {
    Choice {
        value,
        help,
        available,
    }
}

const GUTTERS: &[Choice] = &[
    choice(
        "diagnostics",
        "marks for diagnostics and other features such as breakpoints",
    ),
    choice("line-numbers", "line numbers"),
    choice("spacer", "an empty column"),
    choice("diff", "changes since the last commit"),
    choice(
        "code-action-hint",
        "a mark where a code action is available",
    ),
    choice(
        "folds",
        "marks for lines that can fold, which can be clicked",
    ),
];

pub const STATUSLINE_ELEMENTS: &[Choice] = &[
    choice(
        "mode",
        "The current editor mode (`mode.normal`/`mode.insert`/`mode.select`)",
    ),
    choice("spinner", "A progress spinner indicating LSP activity"),
    choice("file-name", "The path/name of the opened file"),
    choice(
        "file-absolute-path",
        "The absolute path/name of the opened file",
    ),
    choice("file-base-name", "The basename of the opened file"),
    choice(
        "current-working-directory",
        "The name of the current working directory, without its parents",
    ),
    choice(
        "file-modification-indicator",
        "The indicator to show whether the file is modified (`[+]` for unsaved changes, `[conflict]` if another program changed the file too, `[deleted]` if the file is gone)",
    ),
    choice(
        "file-encoding",
        "The encoding of the opened file if it differs from UTF-8",
    ),
    choice("file-line-ending", "The file line endings (CRLF or LF)"),
    choice("file-indent-style", "The file indentation style"),
    choice(
        "read-only-indicator",
        "An indicator that shows `[readonly]` when a file cannot be written",
    ),
    choice(
        "total-line-numbers",
        "The total line numbers of the opened file",
    ),
    choice("file-type", "The type of the opened file"),
    choice(
        "diagnostics",
        "The number of diagnostics in the opened file, for the severities in `diagnostics`",
    ),
    choice(
        "workspace-diagnostics",
        "The number of diagnostics in the workspace, for the severities in `workspace-diagnostics`",
    ),
    choice(
        "selections",
        "The primary selection index out of the number of active selections",
    ),
    choice(
        "primary-selection-length",
        "The number of characters currently in primary selection",
    ),
    choice("position", "The cursor position"),
    choice(
        "position-percentage",
        "The cursor position as a percentage of the total number of lines",
    ),
    choice("separator", "The text set in `separator`"),
    choice(
        "spacer",
        "Inserts a space between elements (multiple/contiguous spacers may be specified)",
    ),
    choice(
        "version-control",
        "The current branch name or detached commit hash of the opened workspace",
    ),
    choice("register", "The current selected register"),
    choice(
        "code-action-hint",
        "Indicator for when code actions are available",
    ),
];

const SEVERITIES: &[Choice] = &[
    choice("hint", ""),
    choice("info", ""),
    choice("warning", ""),
    choice("error", ""),
];

/// A minimum severity.
const DIAGNOSTIC_FILTER: Kind = Kind::Choice(&[
    choice("disable", ""),
    choice("hint", ""),
    choice("info", ""),
    choice("warning", ""),
    choice("error", ""),
]);

const CURSOR_SHAPE: Kind = Kind::Choice(&[
    choice("block", ""),
    choice("bar", ""),
    choice("underline", ""),
    choice("hidden", ""),
]);

/// Every setting, in the order in which the book lists them. Settings of one section are
/// together.
pub const SETTINGS: &[Setting] = &[
    Setting::new(
        "scrolloff", Category::Interface,
        COUNT,
        "Number of lines of padding around the edge of the screen when scrolling",
    ),
    Setting::new("mouse", Category::Interface, Kind::Bool, "Enable mouse mode"),
    Setting::new(
        "mouse-yank-register", Category::Interface,
        Kind::Char,
        "Which register to use for mouse yanks",
    ),
    Setting::new(
        "middle-click-paste", Category::Interface,
        Kind::Bool,
        "Copy text selected with the mouse, and paste it with a middle click",
    ),
    Setting::new(
        "default-yank-register", Category::Editing,
        Kind::Char,
        "Default register used for yank/paste",
    ),
    Setting::new(
        "scroll-lines", Category::Interface,
        Kind::Integer {
            min: None,
            max: None,
        },
        "Number of lines to scroll per scroll wheel step. The sign makes no difference",
    ),
    Setting::new(
        "shell", Category::Advanced,
        Kind::List(&Kind::Text),
        "Shell to use when running external commands",
    )
    .with_default_note("`[\"sh\", \"-c\"]`, or `[\"cmd\", \"/C\"]` on Windows"),
    Setting::new(
        "terminal", Category::Advanced,
        Kind::Optional(&Kind::Table(
            "{ command = \"tmux\", args = [\"split-window\"] }",
        )),
        "Command that opens a terminal for a program being debugged, if the debug adapter asks for one. The program and its arguments are added after `args`",
    )
    .with_default_note(
        "A new pane inside tmux or WezTerm, a new window on Windows, and otherwise unset",
    ),
    Setting::new(
        "line-number", Category::Appearance,
        Kind::Choice(&[
            choice("absolute", "each line's number"),
            choice(
                "relative",
                "the distance from the current line. When unfocused or in insert mode, line numbers are still absolute",
            ),
        ]),
        "Line number display",
    ),
    Setting::new("cursorline", Category::Appearance, Kind::Bool, "Highlight all lines with a cursor"),
    Setting::new(
        "cursorcolumn", Category::Appearance,
        Kind::Bool,
        "Highlight all columns with a cursor",
    ),
    Setting::new(
        "continue-comments", Category::Editing,
        Kind::Bool,
        "Whether to automatically add a line comment token when you create a new line inside a comment",
    ),
    Setting::new(
        "auto-pairs", Category::Editing,
        Kind::OrTable(&Kind::Bool, "{ '(' = ')', '{' = '}' }"),
        "Automatically insert the closing half of a pair such as parentheses, brackets and quotes. A table replaces the default pairs",
    ),
    Setting::new(
        "auto-completion", Category::Editing,
        Kind::Bool,
        "Enable automatic pop up of auto-completion",
    ),
    Setting::new(
        "path-completion", Category::Editing,
        Kind::Bool,
        "Enable filepath completion. Show files and directories if an existing path at the cursor was recognized, either absolute or relative to the current opened document or current working directory (if the buffer is not yet saved)",
    ),
    Setting::new(
        "auto-format", Category::Languages,
        Kind::Bool,
        "Enable automatic formatting on save. In most cases, you also need to enable the `auto-format` setting under `languages.toml`",
    ),
    Setting::new(
        "idle-timeout", Category::Editing,
        COUNT,
        "Time in milliseconds since last keypress before idle timers trigger",
    ),
    Setting::new(
        "completion-timeout", Category::Editing,
        COUNT,
        "Time in milliseconds after typing a word character before completions are shown, set to 5 for instant",
    ),
    Setting::new(
        "preview-completion-insert", Category::Editing,
        Kind::Bool,
        "Whether to apply completion item instantly when selected",
    ),
    Setting::new(
        "completion-trigger-len", Category::Editing,
        COUNT_U8,
        "The min-length of word under cursor to trigger autocompletion",
    ),
    Setting::new(
        "completion-replace", Category::Editing,
        Kind::Bool,
        "Whether to make completions always replace the entire word and not just the part before the cursor",
    ),
    Setting::new("auto-info", Category::Interface, Kind::Bool, "Whether to display info boxes"),
    Setting::new(
        "true-color", Category::Appearance,
        Kind::Bool,
        "Whether to override automatic detection of terminal truecolor support in the event of a false negative",
    ),
    Setting::new(
        "undercurl", Category::Appearance,
        Kind::Bool,
        "Whether to override automatic detection of terminal undercurl support in the event of a false negative",
    ),
    Setting::new(
        "rulers", Category::Appearance,
        Kind::List(&COUNT_U16),
        "List of column positions at which to display the rulers. Can be overridden by language specific `rulers` in `languages.toml` file",
    ),
    Setting::new(
        "bufferline", Category::Appearance,
        Kind::Choice(&[
            choice("never", ""),
            choice("always", ""),
            choice("multiple", "only if more than one buffer is in use"),
        ]),
        "Renders a line at the top of the editor displaying open buffers",
    ),
    Setting::new(
        "color-modes", Category::Appearance,
        Kind::Bool,
        "Whether to color the mode indicator with different colors depending on the mode itself",
    ),
    Setting::new(
        "text-width", Category::Editing,
        COUNT,
        "Maximum line length. Used for the `:reflow` command and soft-wrapping if `soft-wrap.wrap-at-text-width` is set",
    ),
    Setting::new(
        "workspace-lsp-roots", Category::Languages,
        Kind::List(&Kind::Text),
        "Directories relative to the workspace root that are treated as LSP roots. Should only be set in `.nelix/config.toml`",
    ),
    Setting::new(
        "default-line-ending", Category::Files,
        Kind::Choice(&[
            choice(
                "native",
                "the platform's native line ending (`crlf` on Windows, otherwise `lf`)",
            ),
            choice("lf", ""),
            choice("crlf", ""),
            choice_if(cfg!(feature = "unicode-lines"), "ff", UNICODE_LINES),
            choice_if(cfg!(feature = "unicode-lines"), "cr", UNICODE_LINES),
            choice_if(cfg!(feature = "unicode-lines"), "nel", UNICODE_LINES),
        ]),
        "The line ending to use for new documents",
    ),
    Setting::new(
        "insert-final-newline", Category::Files,
        Kind::Bool,
        "Whether to automatically insert a trailing line-ending on write if missing",
    ),
    Setting::new(
        "atomic-save", Category::Files,
        Kind::Bool,
        "Whether to use atomic operations to write documents to disk. This prevents data loss if the editor is interrupted while writing the file, but may confuse some file watching/hot reloading programs. Files of other users and files in temporary directories are always written in place",
    ),
    Setting::new(
        "trim-final-newlines", Category::Files,
        Kind::Bool,
        "Whether to automatically remove line-endings after the final one on write",
    ),
    Setting::new(
        "trim-trailing-whitespace", Category::Files,
        Kind::Bool,
        "Whether to automatically remove whitespace preceding line endings on write",
    ),
    Setting::new(
        "popup-border", Category::Appearance,
        Kind::Choice(&[
            choice("none", ""),
            choice("all", ""),
            choice("popup", ""),
            choice("menu", ""),
        ]),
        "Which floating windows to draw a border around",
    ),
    Setting::new(
        "indent-heuristic", Category::Editing,
        Kind::Choice(&[
            choice(
                "simple",
                "copies the indentation level from the previous line",
            ),
            choice(
                "tree-sitter",
                "computes the indentation based on the syntax tree",
            ),
            choice("hybrid", "combines both approaches"),
        ]),
        "How the indentation for a newly inserted line is computed. If the chosen heuristic is not available, a different one will be used as a fallback (the fallback order being `hybrid` -> `tree-sitter` -> `simple`)",
    ),
    Setting::new(
        "jump-label-alphabet", Category::Editing,
        Kind::Text,
        "The characters that are used to generate two character jump labels. Characters at the start of the alphabet are used first. Each may appear only once",
    ),
    Setting::new(
        "end-of-line-diagnostics", Category::Languages,
        DIAGNOSTIC_FILTER,
        "Minimum severity of diagnostics to render at the end of the line. Set to `disable` to disable entirely. Refer to the settings of `inline-diagnostics` for more details",
    ),
    Setting::new(
        "clipboard-provider", Category::Advanced,
        Kind::OrTable(
            &Kind::Choice(&[
                choice("pasteboard", "macOS"),
                choice("wayland", ""),
                choice("x-clip", ""),
                choice("x-sel", ""),
                choice("win32-yank", ""),
                choice("tmux", ""),
                choice_if(cfg!(windows), "windows", "only on Windows"),
                choice("termux", ""),
                choice_if(
                    cfg!(feature = "term"),
                    "termcode",
                    "the terminal, through OSC 52 codes",
                ),
                choice("none", ""),
            ]),
            "{ custom = { yank = { command = \"cat\", args = [\"test.txt\"] }, paste = { command = \"tee\", args = [\"test.txt\"] }, yank-primary = { command = \"cat\", args = [\"test-primary.txt\"] }, paste-primary = { command = \"tee\", args = [\"test-primary.txt\"] } } }",
        ),
        "Which API to use for clipboard interaction, or a custom command set",
    )
    .with_default_note("Platform and environment specific"),
    Setting::new(
        "editor-config", Category::Files,
        Kind::Bool,
        "Whether to read settings from [EditorConfig](https://editorconfig.org) files",
    ),
    Setting::new(
        "rainbow-brackets", Category::Appearance,
        Kind::Bool,
        "Whether to render rainbow colors for matching brackets. Requires tree-sitter `rainbows.scm` queries for the language",
    ),
    Setting::new(
        "kitty-keyboard-protocol", Category::Advanced,
        Kind::Choice(&[
            choice("auto", "if the terminal supports it"),
            choice("enabled", ""),
            choice("disabled", ""),
        ]),
        "Whether to enable Kitty Keyboard Protocol",
    ),
    Setting::new(
        "statusline.left", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "A list of elements aligned to the left of the statusline",
    ),
    Setting::new(
        "statusline.center", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "A list of elements aligned to the middle of the statusline",
    ),
    Setting::new(
        "statusline.right", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "A list of elements aligned to the right of the statusline",
    ),
    Setting::new(
        "statusline.separator", Category::Appearance,
        Kind::Text,
        "The text shown by the `separator` element",
    ),
    Setting::new(
        "statusline.mode.normal", Category::Appearance,
        Kind::Text,
        "The text shown in the `mode` element for normal mode",
    ),
    Setting::new(
        "statusline.mode.insert", Category::Appearance,
        Kind::Text,
        "The text shown in the `mode` element for insert mode",
    ),
    Setting::new(
        "statusline.mode.select", Category::Appearance,
        Kind::Text,
        "The text shown in the `mode` element for select mode",
    ),
    Setting::new(
        "statusline.diagnostics", Category::Appearance,
        Kind::List(&Kind::Choice(SEVERITIES)),
        "A list of severities which are displayed for the current buffer",
    ),
    Setting::new(
        "statusline.workspace-diagnostics", Category::Appearance,
        Kind::List(&Kind::Choice(SEVERITIES)),
        "A list of severities which are displayed for the workspace",
    ),
    Setting::new(
        "lsp.enable", Category::Languages,
        Kind::Bool,
        "Enables LSP integration. Setting to false will completely disable language servers regardless of language settings",
    ),
    Setting::new(
        "lsp.offer-setup", Category::Languages,
        Kind::Bool,
        "Offer to install the tools for a language when one of its files is opened for the first time",
    ),
    Setting::new(
        "lsp.display-messages", Category::Languages,
        Kind::Bool,
        "Display LSP `window/showMessage` messages below statusline",
    ),
    Setting::new(
        "lsp.display-progress-messages", Category::Languages,
        Kind::Bool,
        "Display LSP progress messages below statusline. By default, only a progress spinner is shown in the statusline, beside the file path",
    ),
    Setting::new(
        "lsp.auto-signature-help", Category::Languages,
        Kind::Bool,
        "Enable automatic popup of signature help (parameter hints)",
    ),
    Setting::new(
        "lsp.auto-document-highlight", Category::Languages,
        Kind::Bool,
        "Automatically highlight symbol references at the cursor",
    ),
    Setting::new(
        "lsp.display-inlay-hints", Category::Languages,
        Kind::Bool,
        "Display inlay hints. You may also have to activate them in the language server config for them to appear, not just in Nelix",
    ),
    Setting::new(
        "lsp.inlay-hints-length-limit", Category::Languages,
        Kind::Optional(&POSITIVE_U8),
        "Maximum displayed length of inlay hints, not counting the `…` that is added when one is cut off. If unset, there is no limit",
    ),
    Setting::new(
        "lsp.display-color-swatches", Category::Languages,
        Kind::Bool,
        "Show color swatches next to colors",
    ),
    Setting::new(
        "lsp.display-signature-help-docs", Category::Languages,
        Kind::Bool,
        "Display docs under signature help popup",
    ),
    Setting::new(
        "lsp.snippets", Category::Languages,
        Kind::Bool,
        "Enables snippet completions. Requires a server restart (`:lsp-restart`) to take effect after `:config-reload`/`:set`",
    ),
    Setting::new(
        "lsp.goto-reference-include-declaration", Category::Languages,
        Kind::Bool,
        "Include declaration in the goto references popup",
    ),
    Setting::new(
        "cursor-shape.normal", Category::Appearance,
        CURSOR_SHAPE,
        "Cursor shape in normal mode",
    ),
    Setting::new(
        "cursor-shape.insert", Category::Appearance,
        CURSOR_SHAPE,
        "Cursor shape in insert mode",
    ),
    Setting::new(
        "cursor-shape.select", Category::Appearance,
        CURSOR_SHAPE,
        "Cursor shape in select mode",
    ),
    Setting::new(
        "file-picker.hidden", Category::Search,
        Kind::Bool,
        "Enables ignoring hidden files",
    ),
    Setting::new(
        "file-picker.follow-symlinks", Category::Search,
        Kind::Bool,
        "Follow symlinks instead of ignoring them",
    ),
    Setting::new(
        "file-picker.deduplicate-links", Category::Search,
        Kind::Bool,
        "Ignore symlinks that point at files already shown in the picker",
    ),
    Setting::new(
        "file-picker.parents", Category::Search,
        Kind::Bool,
        "Enables reading ignore files from parent directories",
    ),
    Setting::new(
        "file-picker.ignore", Category::Search,
        Kind::Bool,
        "Enables reading `.ignore` files",
    ),
    Setting::new(
        "file-picker.git-ignore", Category::Search,
        Kind::Bool,
        "Enables reading `.gitignore` files",
    ),
    Setting::new(
        "file-picker.git-global", Category::Search,
        Kind::Bool,
        "Enables reading global `.gitignore`, whose path is specified in git's config: `core.excludesfile` option",
    ),
    Setting::new(
        "file-picker.git-exclude", Category::Search,
        Kind::Bool,
        "Enables reading `.git/info/exclude` files",
    ),
    Setting::new(
        "file-picker.max-depth", Category::Search,
        Kind::Optional(&COUNT),
        "Maximum depth to recurse. If unset, there is no limit",
    ),
    Setting::new(
        "file-explorer.hidden", Category::Files,
        Kind::Bool,
        "Enables ignoring hidden files",
    ),
    Setting::new(
        "file-explorer.follow-symlinks", Category::Files,
        Kind::Bool,
        "Follow symlinks instead of ignoring them",
    ),
    Setting::new(
        "file-explorer.parents", Category::Files,
        Kind::Bool,
        "Enables reading ignore files from parent directories",
    ),
    Setting::new(
        "file-explorer.ignore", Category::Files,
        Kind::Bool,
        "Enables reading `.ignore` files",
    ),
    Setting::new(
        "file-explorer.git-ignore", Category::Files,
        Kind::Bool,
        "Enables reading `.gitignore` files",
    ),
    Setting::new(
        "file-explorer.git-global", Category::Files,
        Kind::Bool,
        "Enables reading global `.gitignore`, whose path is specified in git's config: `core.excludesfile` option",
    ),
    Setting::new(
        "file-explorer.git-exclude", Category::Files,
        Kind::Bool,
        "Enables reading `.git/info/exclude` files",
    ),
    Setting::new(
        "file-explorer.flatten-dirs", Category::Files,
        Kind::Bool,
        "Enables flattening single child directories",
    ),
    Setting::new(
        "buffer-picker.start-position", Category::Search,
        Kind::Choice(&[
            choice("current", "the current buffer"),
            choice("previous", "the buffer used before it"),
        ]),
        "Controls behavior for which buffer is initially selected",
    ),
    Setting::new(
        "auto-save.focus-lost", Category::Files,
        Kind::Bool,
        "Enable automatic saving on the focus moving away from Nelix. Requires focus event support from your terminal",
    ),
    Setting::new(
        "auto-save.after-delay.enable", Category::Files,
        Kind::Bool,
        "Enable automatic saving after `auto-save.after-delay.timeout` milliseconds have passed since last edit",
    ),
    Setting::new(
        "auto-save.after-delay.timeout", Category::Files,
        COUNT,
        "Time in milliseconds since last edit before auto save timer triggers",
    ),
    Setting::new(
        "search.smart-case", Category::Search,
        Kind::Bool,
        "Enable smart case regex searching (case-insensitive unless pattern contains upper case characters)",
    ),
    Setting::new(
        "search.wrap-around", Category::Search,
        Kind::Bool,
        "Whether the search should wrap after depleting the matches",
    ),
    Setting::new(
        "whitespace.render", Category::Appearance,
        Kind::OrTable(
            &Kind::Choice(&[choice("none", ""), choice("all", "")]),
            "{ default = \"none\", space = \"all\", nbsp = \"all\", nnbsp = \"all\", tab = \"all\", newline = \"none\" }",
        ),
        "Whether to render whitespace. A table sets each kind of whitespace separately, and `default` applies to the kinds that are left out",
    ),
    Setting::new(
        "whitespace.characters.space", Category::Appearance,
        Kind::Char,
        "Character to show for a space",
    ),
    Setting::new(
        "whitespace.characters.nbsp", Category::Appearance,
        Kind::Char,
        "Character to show for a non-breaking space",
    ),
    Setting::new(
        "whitespace.characters.nnbsp", Category::Appearance,
        Kind::Char,
        "Character to show for a narrow non-breaking space",
    ),
    Setting::new(
        "whitespace.characters.tab", Category::Appearance,
        Kind::Char,
        "Character to show at the start of a tab",
    ),
    Setting::new(
        "whitespace.characters.tabpad", Category::Appearance,
        Kind::Char,
        "Character that fills the rest of the width of a tab",
    ),
    Setting::new(
        "whitespace.characters.newline", Category::Appearance,
        Kind::Char,
        "Character to show for a line ending",
    ),
    Setting::new(
        "indent-guides.render", Category::Appearance,
        Kind::Bool,
        "Whether to render indent guides",
    ),
    Setting::new(
        "indent-guides.character", Category::Appearance,
        Kind::Char,
        "Literal character to use for rendering the indent guide",
    ),
    Setting::new(
        "indent-guides.skip-levels", Category::Appearance,
        COUNT_U8,
        "Number of indent levels to skip",
    ),
    Setting::new(
        "gutters.layout", Category::Appearance,
        Kind::List(&Kind::Choice(GUTTERS)),
        "The gutters to display, from left to right. Use `spacer` for space between them and before the text",
    ),
    Setting::new(
        "gutters.line-numbers.min-width", Category::Appearance,
        COUNT,
        "The minimum number of characters to use for line numbers",
    ),
    Setting::new(
        "soft-wrap.enable", Category::Editing,
        Kind::Bool,
        "Whether soft wrapping is enabled",
    ),
    Setting::new(
        "soft-wrap.max-wrap", Category::Editing,
        COUNT_U16,
        "Maximum free space left at the end of the line. Never more than a quarter of the width of the view",
    ),
    Setting::new(
        "soft-wrap.max-indent-retain", Category::Editing,
        COUNT_U16,
        "Maximum indentation to carry over when soft wrapping a line. Never more than two fifths of the width of the view",
    ),
    Setting::new(
        "soft-wrap.wrap-indicator", Category::Editing,
        Kind::Text,
        "Text inserted before soft wrapped lines, highlighted with `ui.virtual.wrap`",
    ),
    Setting::new(
        "soft-wrap.wrap-at-text-width", Category::Editing,
        Kind::Bool,
        "Soft wrap at `text-width` instead of using the full viewport size",
    ),
    Setting::new(
        "smart-tab.enable", Category::Editing,
        Kind::Bool,
        "If set to true, then when the cursor is in a position with non-whitespace to its left, instead of inserting a tab, it will run `move_parent_node_end`. If there is only whitespace to the left, then it inserts a tab as normal. With the default bindings, to explicitly insert a tab character, press Shift-tab",
    ),
    Setting::new(
        "smart-tab.supersede-menu", Category::Editing,
        Kind::Bool,
        "Normally, when a menu is on screen, such as when auto complete is triggered, the tab key is bound to cycling through the items. This means when menus are on screen, one cannot use the tab key to trigger the `smart-tab` command. If this option is set to true, the `smart-tab` command always takes precedence, which means one cannot use the tab key to cycle through menu items. One of the other bindings must be used instead, such as arrow keys or `C-n`/`C-p`",
    ),
    Setting::new(
        "inline-diagnostics.cursor-line", Category::Languages,
        DIAGNOSTIC_FILTER,
        "The minimum severity that a diagnostic must have to be shown inline on the line that contains the primary cursor. Set to `disable` to not show any diagnostics inline. This option does not have any effect when in insert-mode and will only take effect 350ms after moving the cursor to a different line",
    ),
    Setting::new(
        "inline-diagnostics.other-lines", Category::Languages,
        DIAGNOSTIC_FILTER,
        "The minimum severity that a diagnostic must have to be shown inline on a line that does not contain the cursor-line. Set to `disable` to not show any diagnostics inline",
    ),
    Setting::new(
        "inline-diagnostics.min-diagnostic-width", Category::Languages,
        COUNT_U16,
        "The minimum width to keep for the diagnostic text. No diagnostics are shown inline if the view is narrower than this and the prefix",
    ),
    Setting::new(
        "inline-diagnostics.prefix-len", Category::Languages,
        COUNT_U16,
        "How many horizontal bars `─` are rendered before the diagnostic text",
    ),
    Setting::new(
        "inline-diagnostics.max-wrap", Category::Languages,
        COUNT_U16,
        "Equivalent of the `editor.soft-wrap.max-wrap` option for diagnostics",
    ),
    Setting::new(
        "inline-diagnostics.max-diagnostics", Category::Languages,
        COUNT,
        "Maximum number of diagnostics to render inline for a given line",
    ),
    Setting::new(
        "word-completion.enable", Category::Editing,
        Kind::Bool,
        "Whether word completion is enabled",
    ),
    Setting::new(
        "word-completion.trigger-length", Category::Editing,
        POSITIVE_U8,
        "Number of word characters to type before triggering completion",
    ),
    Setting::new(
        "workspace-trust.level", Category::Advanced,
        Kind::Choice(&[
            choice("none", "nothing"),
            choice("servers", "language servers and debug adapters may start"),
            choice("insecure", "everything (discouraged)"),
        ]),
        "What is trusted in every workspace without a grant",
    ),
    Setting::new(
        "workspace-trust.prompt", Category::Advanced,
        Kind::Bool,
        "Whether to show a modal when opening a file in an untrusted workspace. The `[⚠]` indicator is shown regardless",
    ),
    Setting::new(
        "workspace-trust.trusted", Category::Advanced,
        Kind::List(&Kind::Text),
        "Glob patterns whose matching workspaces are trusted without a grant (discouraged). `~` and environment variables are expanded",
    ),
];

#[cfg(test)]
mod test {
    use super::*;
    use crate::editor::WhitespaceRenderValue;
    use serde_json::json;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn from_toml(value: &str) -> Value {
        let table: toml::Table = toml::from_str(&format!("value = {value}")).unwrap();
        serde_json::to_value(&table["value"]).unwrap()
    }

    /// Values that a setting of this kind must accept, and values that it must reject.
    fn samples(kind: &Kind) -> (Vec<Value>, Vec<Value>) {
        match kind {
            Kind::Bool => (
                vec![json!(true), json!(false)],
                vec![json!("true"), json!(1)],
            ),
            Kind::Integer { min, max } => {
                let mut accepted = vec![
                    json!(min.unwrap_or(i32::MIN.into())),
                    json!(max.unwrap_or(u32::MAX.into())),
                ];
                accepted.dedup();
                let below = min.map(|min| json!(min - 1));
                let above = max.map(|max| json!(max + 1));
                let rejected = [below, above, Some(json!("1"))];
                (accepted, rejected.into_iter().flatten().collect())
            }
            Kind::Char => (vec![json!("x")], vec![json!("xy"), json!(""), json!(1)]),
            Kind::Text => (vec![json!("xy")], vec![json!(1)]),
            Kind::Choice(choices) => {
                let values = |available| {
                    choices
                        .iter()
                        .filter(move |choice| choice.available == available)
                        .map(|choice| json!(choice.value))
                };
                let rejected = values(false).chain([json!("unheard-of"), json!(1)]);
                (values(true).collect(), rejected.collect())
            }
            Kind::List(kind) => {
                let list = |values: Vec<Value>| values.into_iter().map(|value| json!([value]));
                let (accepted, rejected) = samples(kind);
                (
                    list(accepted).chain([json!([])]).collect(),
                    list(rejected).chain([json!(1)]).collect(),
                )
            }
            Kind::Table(example) => (vec![from_toml(example)], vec![json!("x"), json!(1)]),
            Kind::OrTable(kind, example) => {
                let (mut accepted, rejected) = samples(kind);
                accepted.push(from_toml(example));
                (accepted, rejected)
            }
            Kind::Optional(kind) => {
                let (mut accepted, rejected) = samples(kind);
                accepted.push(Value::Null);
                (accepted, rejected)
            }
        }
    }

    #[test]
    fn every_field_of_the_config_is_described() {
        fn check(value: &Value, path: &str) {
            if Setting::find(path).is_some() {
                return;
            }
            let fields = value.as_object().unwrap_or_else(|| {
                panic!("add `{path}` to SETTINGS in nelix-view/src/editor/settings.rs")
            });
            for (key, value) in fields {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                check(value, &path);
            }
        }
        check(&Config::default().to_json(), "");
    }

    #[test]
    fn every_description_has_one_field_of_the_config() {
        let mut names = BTreeSet::new();
        let mut sections = Vec::new();
        for setting in SETTINGS {
            let name = setting.name;
            assert!(names.insert(name), "`{name}` is described twice");
            assert!(
                Config::default().setting(name).is_some(),
                "`{name}` is not a setting"
            );
            assert!(!setting.help.is_empty() && !setting.help.contains('\n'));
            if sections.last() != Some(&setting.section()) {
                assert!(
                    !sections.contains(&setting.section()),
                    "`{name}` is apart from the rest of its section"
                );
                sections.push(setting.section());
            }
        }
    }

    #[test]
    fn settings_accept_exactly_the_values_described() {
        let config = Config::default();
        for setting in SETTINGS {
            let name = setting.name;
            let (accepted, mut rejected) = samples(&setting.kind);
            if !matches!(setting.kind, Kind::Optional(_)) {
                rejected.push(Value::Null);
            }
            for value in accepted {
                let changed = config
                    .with_setting(name, value.clone())
                    .unwrap_or_else(|err| panic!("`{name}` rejects {value}: {err}"));
                // This also finds keys that are missing from the example of a table.
                assert_eq!(changed.setting(name), Some(value), "`{name}`");
            }
            for value in rejected {
                assert!(
                    config.with_setting(name, value.clone()).is_err(),
                    "`{name}` accepts {value}"
                );
            }
        }
    }

    #[test]
    fn every_choice_is_described() {
        // Serde lists the values it knows when it rejects one: "unknown variant `unheard-of`,
        // expected one of `a`, `b`".
        fn known_values(error: &str) -> BTreeSet<String> {
            let (_, expected) = error
                .split_once("expected ")
                .unwrap_or_else(|| panic!("no list of values in: {error}"));
            let values = expected.split('`').skip(1).step_by(2);
            values.map(str::to_owned).collect()
        }

        let unknown = json!("unheard-of");
        for setting in SETTINGS {
            let (choices, table, value) = match setting.kind {
                Kind::Choice(choices) => (choices, None, unknown.clone()),
                Kind::OrTable(Kind::Choice(choices), table) => {
                    (*choices, Some(table), unknown.clone())
                }
                Kind::List(Kind::Choice(choices)) => (*choices, None, json!([unknown])),
                _ => continue,
            };
            let mut described: BTreeSet<_> = choices
                .iter()
                .filter(|choice| choice.available)
                .map(|choice| choice.value.to_owned())
                .collect();

            let error = if setting.name == "whitespace.render" {
                // The error for the setting itself doesn't list the values.
                serde_json::from_value::<WhitespaceRenderValue>(value)
                    .unwrap_err()
                    .to_string()
            } else {
                // Here the table is one more variant, named by its only key.
                if let Some(table) = table.map(from_toml) {
                    described.extend(table.as_object().unwrap().keys().cloned());
                }
                Config::default()
                    .with_setting(setting.name, value)
                    .unwrap_err()
                    .to_string()
            };
            assert_eq!(known_values(&error), described, "`{}`", setting.name);
        }
    }

    #[test]
    fn values_are_read_by_kind() {
        let parse = |name, input| Setting::find(name).unwrap().kind.parse(input).ok();
        assert_eq!(parse("scrolloff", "3"), Some(json!(3)));
        assert_eq!(parse("scrolloff", "three"), None);
        assert_eq!(parse("statusline.separator", "3"), Some(json!("3")));
        assert_eq!(parse("file-picker.max-depth", "3"), Some(json!(3)));
        assert_eq!(parse("file-picker.max-depth", "null"), Some(Value::Null));
        assert_eq!(parse("whitespace.render", "all"), Some(json!("all")));
        assert_eq!(
            parse("whitespace.render", r#"{"tab": "all"}"#),
            Some(json!({"tab": "all"}))
        );
    }

    fn book() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../book/src")
    }

    #[test]
    fn every_section_is_in_the_book() {
        let page = std::fs::read_to_string(book().join("editor.md")).unwrap();
        for setting in SETTINGS {
            let section = setting.section().unwrap_or("editor");
            let include = format!("{{{{#include ./generated/settings.md:{section}}}}}");
            assert!(page.contains(&include), "add {include} to editor.md");
        }
    }

    #[test]
    fn examples_in_the_book_are_valid() {
        /// Finds keys that were ignored, because some tables allow unknown ones.
        fn check_keys(example: &Value, loaded: &Value, path: &str) {
            let (Some(example), Some(loaded)) = (example.as_object(), loaded.as_object()) else {
                return;
            };
            for (key, value) in example {
                let path = format!("{path}.{key}");
                let loaded = loaded
                    .get(key)
                    .unwrap_or_else(|| panic!("`{path}` is not a setting"));
                check_keys(value, loaded, &path);
            }
        }

        let mut checked = 0;
        for entry in std::fs::read_dir(book()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "md") {
                continue;
            }
            let page = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            for block in page.split("```toml\n").skip(1) {
                let block = block.split("```").next().unwrap();
                if !block.contains("[editor") {
                    continue;
                }
                let context = format!("{}:\n{block}", path.display());
                let example: toml::Table =
                    toml::from_str(block).unwrap_or_else(|err| panic!("{err} in {context}"));
                let config: Config = example["editor"]
                    .clone()
                    .try_into()
                    .unwrap_or_else(|err| panic!("{err} in {context}"));
                let example = serde_json::to_value(&example["editor"]).unwrap();
                check_keys(&example, &config.to_json(), "editor");
                checked += 1;
            }
        }
        assert!(checked > 10, "found only {checked} examples");
    }
}
