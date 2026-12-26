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
        "The mode, in the words of `mode.normal`, `mode.insert` and `mode.select`",
    ),
    choice("spinner", "A spinner while a language server is busy"),
    choice("file-name", "The path of the file"),
    choice("file-absolute-path", "The full path of the file"),
    choice("file-base-name", "The name of the file, without its folder"),
    choice(
        "current-working-directory",
        "The name of the current directory",
    ),
    choice(
        "file-modification-indicator",
        "The indicator to show whether the file is modified (`[+]` for unsaved changes, `[conflict]` if another program changed the file too, `[deleted]` if the file is gone)",
    ),
    choice(
        "file-encoding",
        "The encoding of the file, if it isn't UTF-8",
    ),
    choice(
        "file-line-ending",
        "The line ending of the file, such as CRLF or LF",
    ),
    choice("file-indent-style", "How the file is indented"),
    choice(
        "read-only-indicator",
        "`[readonly]` if the file can't be saved",
    ),
    choice("total-line-numbers", "The number of lines in the file"),
    choice("file-type", "The language of the file"),
    choice(
        "diagnostics",
        "The number of problems in the file, of the kinds in `diagnostics`",
    ),
    choice(
        "workspace-diagnostics",
        "The number of problems in the workspace, of the kinds in `workspace-diagnostics`",
    ),
    choice(
        "selections",
        "The number of selections, and which one is the primary one",
    ),
    choice(
        "primary-selection-length",
        "The number of characters in the primary selection",
    ),
    choice("position", "The line and column of the cursor"),
    choice(
        "position-percentage",
        "How far down the file the cursor is, as a percentage",
    ),
    choice("separator", "The text set in `separator`"),
    choice("spacer", "A space. You can use several"),
    choice(
        "version-control",
        "The git branch, or the commit if there is no branch",
    ),
    choice("register", "The register you chose"),
    choice(
        "code-action-hint",
        "A mark when there are code actions at the cursor",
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
        "Lines to keep visible above and below the cursor when scrolling",
    ),
    Setting::new("mouse", Category::Interface, Kind::Bool, "Use the mouse"),
    Setting::new(
        "mouse-yank-register", Category::Interface,
        Kind::Char,
        "Register for text that you select with the mouse",
    ),
    Setting::new(
        "middle-click-paste", Category::Interface,
        Kind::Bool,
        "Copy text selected with the mouse, and paste it with a middle click",
    ),
    Setting::new(
        "default-yank-register", Category::Editing,
        Kind::Char,
        "Register to copy to and paste from if you don't choose one. Use `+` for the system clipboard",
    ),
    Setting::new(
        "scroll-lines", Category::Interface,
        Kind::Integer {
            min: None,
            max: None,
        },
        "Lines to scroll for each step of the scroll wheel. The sign makes no difference",
    ),
    Setting::new(
        "shell", Category::Advanced,
        Kind::List(&Kind::Text),
        "Shell that runs your shell commands",
    )
    .with_default_note("`[\"sh\", \"-c\"]`, or `[\"cmd\", \"/C\"]` on Windows"),
    Setting::new(
        "terminal", Category::Advanced,
        Kind::Optional(&Kind::Table(
            "{ command = \"tmux\", args = [\"split-window\"] }",
        )),
        "Command that opens a terminal for a program you debug, if the debug adapter asks for one. The program and its arguments are added after `args`",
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
        "How to number the lines",
    ),
    Setting::new("cursorline", Category::Appearance, Kind::Bool, "Highlight every line with a cursor"),
    Setting::new(
        "cursorcolumn", Category::Appearance,
        Kind::Bool,
        "Highlight every column with a cursor",
    ),
    Setting::new(
        "continue-comments", Category::Editing,
        Kind::Bool,
        "Start a new line inside a comment as a comment too",
    ),
    Setting::new(
        "auto-pairs", Category::Editing,
        Kind::OrTable(&Kind::Bool, "{ '(' = ')', '{' = '}' }"),
        "Type the second half of a pair such as brackets or quotes for you. A table replaces the default pairs",
    ),
    Setting::new(
        "auto-completion", Category::Editing,
        Kind::Bool,
        "Show completions while you type",
    ),
    Setting::new(
        "path-completion", Category::Editing,
        Kind::Bool,
        "Complete paths of files, from the folder of this file or from the root",
    ),
    Setting::new(
        "auto-format", Category::Languages,
        Kind::Bool,
        "Format files when they are saved, for languages that have `auto-format` on in `languages.toml`",
    ),
    Setting::new(
        "idle-timeout", Category::Editing,
        COUNT,
        "Milliseconds without a key press before Nelix does background work, such as highlighting the symbol under the cursor",
    ),
    Setting::new(
        "completion-timeout", Category::Editing,
        COUNT,
        "Milliseconds between typing a letter and showing completions. Set it to 5 for at once",
    ),
    Setting::new(
        "preview-completion-insert", Category::Editing,
        Kind::Bool,
        "Show the selected completion in the text before you accept it",
    ),
    Setting::new(
        "completion-trigger-len", Category::Editing,
        COUNT_U8,
        "Letters to type before completions are shown",
    ),
    Setting::new(
        "completion-replace", Category::Editing,
        Kind::Bool,
        "Replace the whole word with a completion, not only the part before the cursor",
    ),
    Setting::new("auto-info", Category::Interface, Kind::Bool, "Show which keys can come next, and other hints"),
    Setting::new(
        "true-color", Category::Appearance,
        Kind::Bool,
        "Use all colors even if the terminal doesn't seem to support them",
    ),
    Setting::new(
        "undercurl", Category::Appearance,
        Kind::Bool,
        "Use curly underlines even if the terminal doesn't seem to support them",
    ),
    Setting::new(
        "rulers", Category::Appearance,
        Kind::List(&COUNT_U16),
        "Columns that get a vertical line. A language can have its own in `languages.toml`",
    ),
    Setting::new(
        "bufferline", Category::Appearance,
        Kind::Choice(&[
            choice("never", ""),
            choice("always", ""),
            choice("multiple", "only if more than one buffer is in use"),
        ]),
        "Show the open files in a line at the top",
    ),
    Setting::new(
        "command-line", Category::Appearance,
        Kind::Choice(&[
            choice("floating", "in a window over the text"),
            choice("bottom", "in the last line of the screen"),
        ]),
        "Where you type commands, searches and names",
    ),
    Setting::new(
        "file-tree-position", Category::Appearance,
        Kind::Choice(&[
            choice("left", ""),
            choice("right", ""),
            choice("floating", "in a window over the text, which closes when you open a file"),
        ]),
        "Where the file tree is",
    ),
    Setting::new(
        "nerd-fonts", Category::Appearance,
        Kind::Choice(&[
            choice("auto", "in Kitty, Ghostty and WezTerm, which bring the icons along"),
            choice("always", "for a terminal that uses a [Nerd Font](https://www.nerdfonts.com)"),
            choice("never", ""),
        ]),
        "Show icons in the file tree and the command line",
    ),
    Setting::new(
        "color-modes", Category::Appearance,
        Kind::Bool,
        "Give the mode in the status line a color for each mode",
    ),
    Setting::new(
        "text-width", Category::Editing,
        COUNT,
        "Longest line that `:reflow` makes. Also where long lines wrap if `soft-wrap.wrap-at-text-width` is on",
    ),
    Setting::new(
        "workspace-lsp-roots", Category::Languages,
        Kind::List(&Kind::Text),
        "Folders in the workspace that language servers treat as projects of their own. Set this only in `.nelix/config.toml`",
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
        "Line ending of new files",
    ),
    Setting::new(
        "insert-final-newline", Category::Files,
        Kind::Bool,
        "End the last line with a line ending when saving",
    ),
    Setting::new(
        "atomic-save", Category::Files,
        Kind::Bool,
        "Save to a new file that then takes the place of the old one, so that nothing is lost if saving is interrupted. Turn this off if another program doesn't notice your changes. Files of other users and in temporary folders are always written in place",
    ),
    Setting::new(
        "trim-final-newlines", Category::Files,
        Kind::Bool,
        "Remove empty lines at the end of the file when saving",
    ),
    Setting::new(
        "trim-trailing-whitespace", Category::Files,
        Kind::Bool,
        "Remove spaces at the ends of lines when saving",
    ),
    Setting::new(
        "popup-border", Category::Appearance,
        Kind::Choice(&[
            choice("none", ""),
            choice("all", ""),
            choice("popup", ""),
            choice("menu", ""),
        ]),
        "Floating windows that have a border",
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
        "How to indent a new line. If the language doesn't support one, the next is used: `hybrid`, `tree-sitter`, `simple`",
    ),
    Setting::new(
        "jump-label-alphabet", Category::Editing,
        Kind::Text,
        "Characters for the labels of `gw`. The first ones are used most. Each may appear only once",
    ),
    Setting::new(
        "end-of-line-diagnostics", Category::Languages,
        DIAGNOSTIC_FILTER,
        "Show problems at the end of the line if they are at least this serious. `disable` shows none",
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
        "How to reach the system clipboard, or your own commands for it",
    )
    .with_default_note("Platform and environment specific"),
    Setting::new(
        "editor-config", Category::Files,
        Kind::Bool,
        "Follow the settings in [EditorConfig](https://editorconfig.org) files",
    ),
    Setting::new(
        "rainbow-brackets", Category::Appearance,
        Kind::Bool,
        "Give each level of brackets its own color, in languages that support it",
    ),
    Setting::new(
        "kitty-keyboard-protocol", Category::Advanced,
        Kind::Choice(&[
            choice("auto", "if the terminal supports it"),
            choice("enabled", ""),
            choice("disabled", ""),
        ]),
        "Use the Kitty keyboard protocol, which tells more keys apart",
    ),
    Setting::new(
        "statusline.left", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "Elements on the left",
    ),
    Setting::new(
        "statusline.center", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "Elements in the middle",
    ),
    Setting::new(
        "statusline.right", Category::Appearance,
        Kind::List(&Kind::Choice(STATUSLINE_ELEMENTS)),
        "Elements on the right",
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
        "Which problems the `diagnostics` element counts",
    ),
    Setting::new(
        "statusline.workspace-diagnostics", Category::Appearance,
        Kind::List(&Kind::Choice(SEVERITIES)),
        "Which problems the `workspace-diagnostics` element counts",
    ),
    Setting::new(
        "lsp.enable", Category::Languages,
        Kind::Bool,
        "Use language servers. If this is off, none of them starts, whatever the language says",
    ),
    Setting::new(
        "lsp.offer-setup", Category::Languages,
        Kind::Bool,
        "Offer to install the tools for a language when one of its files is opened for the first time",
    ),
    Setting::new(
        "lsp.display-messages", Category::Languages,
        Kind::Bool,
        "Show messages from language servers below the status line",
    ),
    Setting::new(
        "lsp.display-progress-messages", Category::Languages,
        Kind::Bool,
        "Show below the status line what language servers are doing, not only that they are busy",
    ),
    Setting::new(
        "lsp.auto-signature-help", Category::Languages,
        Kind::Bool,
        "Show the parameters of a function while you type a call",
    ),
    Setting::new(
        "lsp.auto-document-highlight", Category::Languages,
        Kind::Bool,
        "Highlight the other uses of the symbol under the cursor",
    ),
    Setting::new(
        "lsp.display-inlay-hints", Category::Languages,
        Kind::Bool,
        "Show hints between the code, such as inferred types. Some language servers have a setting of their own that must be on too",
    ),
    Setting::new(
        "lsp.inlay-hints-length-limit", Category::Languages,
        Kind::Optional(&POSITIVE_U8),
        "Longest inlay hint to show in full. The rest is cut off and replaced by `…`",
    ),
    Setting::new(
        "lsp.display-color-swatches", Category::Languages,
        Kind::Bool,
        "Show a sample beside each color in the code",
    ),
    Setting::new(
        "lsp.display-signature-help-docs", Category::Languages,
        Kind::Bool,
        "Show the documentation of the function with its parameters",
    ),
    Setting::new(
        "lsp.snippets", Category::Languages,
        Kind::Bool,
        "Offer completions with places to fill in. After you change this, run `:lsp-restart`",
    ),
    Setting::new(
        "lsp.goto-reference-include-declaration", Category::Languages,
        Kind::Bool,
        "Include the declaration in the list of references",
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
        "Leave out hidden files",
    ),
    Setting::new(
        "file-picker.follow-symlinks", Category::Search,
        Kind::Bool,
        "Follow symbolic links",
    ),
    Setting::new(
        "file-picker.deduplicate-links", Category::Search,
        Kind::Bool,
        "Leave out symbolic links to files that are in the list already",
    ),
    Setting::new(
        "file-picker.parents", Category::Search,
        Kind::Bool,
        "Read ignore files in the folders above too",
    ),
    Setting::new(
        "file-picker.ignore", Category::Search,
        Kind::Bool,
        "Leave out what `.ignore` files list",
    ),
    Setting::new(
        "file-picker.git-ignore", Category::Search,
        Kind::Bool,
        "Leave out what `.gitignore` files list",
    ),
    Setting::new(
        "file-picker.git-global", Category::Search,
        Kind::Bool,
        "Leave out what your global `.gitignore` lists, the file that `core.excludesFile` in the git config names",
    ),
    Setting::new(
        "file-picker.git-exclude", Category::Search,
        Kind::Bool,
        "Leave out what `.git/info/exclude` lists",
    ),
    Setting::new(
        "file-picker.max-depth", Category::Search,
        Kind::Optional(&COUNT),
        "How many folders deep to look",
    ),
    Setting::new(
        "file-explorer.hidden", Category::Files,
        Kind::Bool,
        "Leave out hidden files",
    ),
    Setting::new(
        "file-explorer.follow-symlinks", Category::Files,
        Kind::Bool,
        "Follow symbolic links",
    ),
    Setting::new(
        "file-explorer.parents", Category::Files,
        Kind::Bool,
        "Read ignore files in the folders above too",
    ),
    Setting::new(
        "file-explorer.ignore", Category::Files,
        Kind::Bool,
        "Leave out what `.ignore` files list",
    ),
    Setting::new(
        "file-explorer.git-ignore", Category::Files,
        Kind::Bool,
        "Leave out what `.gitignore` files list",
    ),
    Setting::new(
        "file-explorer.git-global", Category::Files,
        Kind::Bool,
        "Leave out what your global `.gitignore` lists, the file that `core.excludesFile` in the git config names",
    ),
    Setting::new(
        "file-explorer.git-exclude", Category::Files,
        Kind::Bool,
        "Leave out what `.git/info/exclude` lists",
    ),
    Setting::new(
        "file-explorer.flatten-dirs", Category::Files,
        Kind::Bool,
        "Show a folder with only one folder in it as one item",
    ),
    Setting::new(
        "buffer-picker.start-position", Category::Search,
        Kind::Choice(&[
            choice("current", "the current buffer"),
            choice("previous", "the buffer used before it"),
        ]),
        "The file that is selected when the list opens",
    ),
    Setting::new(
        "auto-save.focus-lost", Category::Files,
        Kind::Bool,
        "Save when you go to another window. The terminal must support focus events",
    ),
    Setting::new(
        "auto-save.after-delay.enable", Category::Files,
        Kind::Bool,
        "Save a moment after the last change",
    ),
    Setting::new(
        "auto-save.after-delay.timeout", Category::Files,
        COUNT,
        "Milliseconds between the last change and saving",
    ),
    Setting::new(
        "search.smart-case", Category::Search,
        Kind::Bool,
        "Match upper and lowercase alike, unless the pattern has a capital letter",
    ),
    Setting::new(
        "search.wrap-around", Category::Search,
        Kind::Bool,
        "Go on from the other end of the file after the last match",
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
        "Show a line for each level of indentation",
    ),
    Setting::new(
        "indent-guides.character", Category::Appearance,
        Kind::Char,
        "Character that the lines are drawn with",
    ),
    Setting::new(
        "indent-guides.skip-levels", Category::Appearance,
        COUNT_U8,
        "Levels of indentation without a line, from the left",
    ),
    Setting::new(
        "gutters.layout", Category::Appearance,
        Kind::List(&Kind::Choice(GUTTERS)),
        "The gutters to display, from left to right. Use `spacer` for space between them and before the text",
    ),
    Setting::new(
        "gutters.line-numbers.min-width", Category::Appearance,
        COUNT,
        "Smallest width of the line numbers, in characters",
    ),
    Setting::new(
        "soft-wrap.enable", Category::Editing,
        Kind::Bool,
        "Show long lines on several rows",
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
        "Wrap at `text-width` instead of the edge of the window",
    ),
    Setting::new(
        "smart-tab.enable", Category::Editing,
        Kind::Bool,
        "In insert mode, `Tab` goes to the end of the part of the code you are in, unless only spaces are to the left of the cursor. Shift-Tab always inserts a tab",
    ),
    Setting::new(
        "smart-tab.supersede-menu", Category::Editing,
        Kind::Bool,
        "`Tab` does this even while a menu such as the completions is open. You then choose from the menu with the arrow keys or Ctrl-n and Ctrl-p",
    ),
    Setting::new(
        "inline-diagnostics.cursor-line", Category::Languages,
        DIAGNOSTIC_FILTER,
        "Show problems below the line with the cursor if they are at least this serious. `disable` shows none. They appear a moment after you go to the line, and not in insert mode",
    ),
    Setting::new(
        "inline-diagnostics.other-lines", Category::Languages,
        DIAGNOSTIC_FILTER,
        "Show problems below the other lines if they are at least this serious. `disable` shows none",
    ),
    Setting::new(
        "inline-diagnostics.min-diagnostic-width", Category::Languages,
        COUNT_U16,
        "Smallest width for the text. In a narrower window, no problems are shown below the code",
    ),
    Setting::new(
        "inline-diagnostics.prefix-len", Category::Languages,
        COUNT_U16,
        "Length of the line `─` before the text",
    ),
    Setting::new(
        "inline-diagnostics.max-wrap", Category::Languages,
        COUNT_U16,
        "The same as `soft-wrap.max-wrap`, for this text",
    ),
    Setting::new(
        "inline-diagnostics.max-diagnostics", Category::Languages,
        COUNT,
        "Most problems to show for one line",
    ),
    Setting::new(
        "word-completion.enable", Category::Editing,
        Kind::Bool,
        "Offer words from open files as completions",
    ),
    Setting::new(
        "word-completion.trigger-length", Category::Editing,
        POSITIVE_U8,
        "Letters to type before words are offered",
    ),
    Setting::new(
        "workspace-trust.level", Category::Advanced,
        Kind::Choice(&[
            choice("none", "nothing"),
            choice("servers", "language servers and debug adapters may start"),
            choice("insecure", "everything (discouraged)"),
        ]),
        "What every workspace may do before you trust it",
    ),
    Setting::new(
        "workspace-trust.prompt", Category::Advanced,
        Kind::Bool,
        "Ask whether to trust a workspace. The `[⚠]` mark is shown either way",
    ),
    Setting::new(
        "workspace-trust.trusted", Category::Advanced,
        Kind::List(&Kind::Text),
        "Patterns for the paths of workspaces to trust without asking (discouraged). `~` and environment variables work",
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
