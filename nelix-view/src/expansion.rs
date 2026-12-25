use std::{borrow::Cow, process::Output};

use nelix_core::command_line::{ExpansionKind, Token, TokenKind, Tokenizer};

use anyhow::{Result, anyhow, bail, ensure};

use crate::Editor;

/// Variables that can be expanded in the command mode (`:`) via the expansion syntax.
///
/// For example `%{cursor_line}`.
//
// To add a new variable follow these steps:
//
// * Add the new enum member to `Variable` below.
// * Add an item to the `VARIANTS` constant - this enables completion.
// * Add a branch in `Variable::as_str`, converting the name from TitleCase to snake_case.
// * Add a branch in `Variable::from_name` with the reverse association.
// * Add a branch in the `expand_variable` function to read the value from the editor.
// * Add the new variable to the documentation in `book/src/command-line.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variable {
    /// The one-indexed line number of the primary cursor in the currently focused document.
    CursorLine,
    /// The one-indexed column number of the primary cursor in the currently focused document.
    ///
    /// Note that this is the count of grapheme clusters from the start of the line (regardless of
    /// softwrap) - the same as the `position` element in the statusline.
    CursorColumn,
    /// The display name of the currently focused document.
    ///
    /// This corresponds to `crate::Document::display_name`.
    BufferName,
    /// The absolute path of the currently focused document. For scratch buffers this will default
    /// to the current working directory.
    FilePathAbsolute,
    /// A string containing the line-ending of the currently focused document.
    LineEnding,
    /// Curreng working directory
    CurrentWorkingDirectory,
    /// Nearest ancestor directory of the current working directory that contains `.git`, `.svn`, `jj` or `.nelix`
    WorkspaceDirectory,
    // The name of current buffers language as set in `languages.toml`
    Language,
    // Primary selection
    Selection,
    // The one-indexed line number of the start of the primary selection in the currently focused document.
    SelectionLineStart,
    // The one-indexed line number of the end of the primary selection in the currently focused document.
    SelectionLineEnd,
}

impl Variable {
    pub const VARIANTS: &'static [Self] = &[
        Self::CursorLine,
        Self::CursorColumn,
        Self::BufferName,
        Self::FilePathAbsolute,
        Self::LineEnding,
        Self::CurrentWorkingDirectory,
        Self::WorkspaceDirectory,
        Self::Language,
        Self::Selection,
        Self::SelectionLineStart,
        Self::SelectionLineEnd,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CursorLine => "cursor_line",
            Self::CursorColumn => "cursor_column",
            Self::BufferName => "buffer_name",
            Self::FilePathAbsolute => "file_path_absolute",
            Self::LineEnding => "line_ending",
            Self::CurrentWorkingDirectory => "current_working_directory",
            Self::WorkspaceDirectory => "workspace_directory",
            Self::Language => "language",
            Self::Selection => "selection",
            Self::SelectionLineStart => "selection_line_start",
            Self::SelectionLineEnd => "selection_line_end",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "cursor_line" => Some(Self::CursorLine),
            "cursor_column" => Some(Self::CursorColumn),
            "buffer_name" => Some(Self::BufferName),
            "file_path_absolute" => Some(Self::FilePathAbsolute),
            "line_ending" => Some(Self::LineEnding),
            "workspace_directory" => Some(Self::WorkspaceDirectory),
            "current_working_directory" => Some(Self::CurrentWorkingDirectory),
            "language" => Some(Self::Language),
            "selection" => Some(Self::Selection),
            "selection_line_start" => Some(Self::SelectionLineStart),
            "selection_line_end" => Some(Self::SelectionLineEnd),
            _ => None,
        }
    }
}

/// Runs a shell command for a `%sh{..}` expansion and returns its output.
pub type RunShell<'a> = dyn FnMut(&str) -> Result<String> + 'a;

/// Expands the given command line token, using `shell` to run shell commands.
///
/// Note that the lifetime of the expanded variable is only bound to the input token and not the
/// `Editor`. See `expand_variable` below for more discussion of lifetimes.
pub fn expand<'a>(editor: &Editor, token: Token<'a>, shell: &mut RunShell) -> Result<Cow<'a, str>> {
    // Note: see the `TokenKind` documentation for more details on how each branch should expand.
    match token.kind {
        TokenKind::Unquoted | TokenKind::Quoted(_) => Ok(token.content),
        TokenKind::Expansion(ExpansionKind::Variable) => {
            let var = Variable::from_name(&token.content)
                .ok_or_else(|| anyhow!("unknown variable '{}'", token.content))?;

            expand_variable(editor, var)
        }
        TokenKind::Expansion(ExpansionKind::Unicode) => {
            if let Some(ch) = u32::from_str_radix(token.content.as_ref(), 16)
                .ok()
                .and_then(char::from_u32)
            {
                Ok(Cow::Owned(ch.to_string()))
            } else {
                Err(anyhow!(
                    "could not interpret '{}' as a Unicode character code",
                    token.content
                ))
            }
        }
        TokenKind::Expand => expand_inner(editor, token.content, shell),
        TokenKind::Expansion(ExpansionKind::Shell) => {
            // Recursively expand the expansion's content before executing the shell command.
            let command = expand_inner(editor, token.content, shell)?;
            shell(&command).map(Cow::Owned)
        }
        TokenKind::Expansion(ExpansionKind::Register) => expand_register(editor, token.content),
        // Note: see the docs for this variant.
        TokenKind::ExpansionKind => unreachable!(
            "expansion name tokens cannot be emitted when command line validation is enabled"
        ),
    }
}

/// Shell expansions that run after the expansion of everything else, so that the event loop doesn't
/// have to wait for them. Until then, a placeholder stands for the output of each.
#[derive(Debug, Default)]
pub struct DeferredShell {
    commands: Vec<String>,
}

/// Encloses the number of a command in a placeholder. Arguments of programs can't contain it.
const PLACEHOLDER: char = '\0';

impl DeferredShell {
    /// Returns the placeholder for the output of `command`, which can contain earlier ones.
    pub fn defer(&mut self, command: &str) -> String {
        self.commands.push(command.to_owned());
        format!("{PLACEHOLDER}{}{PLACEHOLDER}", self.commands.len() - 1)
    }

    /// Runs the commands one after another. Dropping the future kills the current one.
    pub async fn run(self, shell: &[String]) -> Result<ShellOutputs> {
        use std::process::Stdio;

        let mut outputs = ShellOutputs(Vec::with_capacity(self.commands.len()));
        for command in &self.commands {
            let command = outputs.fill_in(command);
            let Some((program, args)) = shell.split_first() else {
                bail!("No shell set");
            };
            let output = tokio::process::Command::new(program)
                .args(args)
                .arg(&command)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true)
                .output()
                .await
                .map_err(|err| anyhow!("Failed to start shell: {err}"))?;
            outputs.0.push(shell_output(&command, &output));
        }
        Ok(outputs)
    }
}

/// What the commands of a [`DeferredShell`] printed.
#[derive(Debug)]
pub struct ShellOutputs(Vec<String>);

impl ShellOutputs {
    /// Replaces the placeholders in `text`.
    pub fn fill_in(&self, text: &str) -> String {
        // The parts between two delimiters are numbers.
        text.split(PLACEHOLDER)
            .enumerate()
            .map(|(i, part)| {
                let output = (i % 2 == 1)
                    .then(|| part.parse::<usize>().ok())
                    .flatten()
                    .and_then(|number| self.0.get(number));
                output.map_or(part, String::as_str)
            })
            .collect()
    }
}

/// The text that a shell expansion is replaced with, given the output of its command.
pub fn shell_output(command: &str, output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();

    if !output.stderr.is_empty() {
        log::warn!(
            "Shell expansion command `{command}` failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // Trim exactly one trailing line ending if it exists.
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    text
}

/// Expand a register's contents
pub fn expand_register<'a>(editor: &Editor, content: Cow<'a, str>) -> Result<Cow<'a, str>> {
    let mut chars = content.chars();
    let Some(r) = chars.next() else {
        bail!("Missing register name");
    };
    ensure!(
        chars.next().is_none(),
        "Invalid register `{content}`: should only be a single character"
    );
    match editor.registers.read(r, editor) {
        Some(values) => Ok(Cow::Owned(values.collect())),
        None => Ok(Cow::Borrowed("")),
    }
}

/// Expand a token's contents recursively.
fn expand_inner<'a>(
    editor: &Editor,
    content: Cow<'a, str>,
    shell: &mut RunShell,
) -> Result<Cow<'a, str>> {
    let mut escaped = String::new();
    let mut start = 0;

    while let Some(offset) = content[start..].find('%') {
        let idx = start + offset;
        if content.as_bytes().get(idx + '%'.len_utf8()).copied() == Some(b'%') {
            // Treat two percents in a row as an escaped percent.
            escaped.push_str(&content[start..=idx]);
            // Skip over both percents.
            start = idx + ('%'.len_utf8() * 2);
        } else {
            // Otherwise interpret the percent as an expansion. Push up to (but not
            // including) the percent token.
            escaped.push_str(&content[start..idx]);
            // Then parse the expansion,
            let mut tokenizer = Tokenizer::new(&content[idx..], true);
            let token = tokenizer
                .parse_percent_token()
                .unwrap()
                .map_err(|err| anyhow!("{err}"))?;
            // expand it (this is the recursive part),
            let expanded = expand(editor, token, shell)?;
            escaped.push_str(expanded.as_ref());
            // and move forward to the end of the expansion.
            start = idx + tokenizer.pos();
        }
    }

    if escaped.is_empty() {
        Ok(content)
    } else {
        escaped.push_str(&content[start..]);
        Ok(Cow::Owned(escaped))
    }
}

// Note: the lifetime of the expanded variable (the `Cow`) must not be tied to the lifetime of
// the borrow of `Editor`. That would prevent commands from mutating the `Editor` until the
// command consumed or cloned all arguments - this is poor ergonomics. A sensible thing for this
// function to return then, instead, would normally be a `String`. We can return some statically
// known strings like the scratch buffer name or line ending strings though, so this function
// returns a `Cow<'static, str>` instead.
fn expand_variable(editor: &Editor, variable: Variable) -> Result<Cow<'static, str>> {
    let (view, doc) = current_ref!(editor);
    let text = doc.text().slice(..);

    match variable {
        Variable::CursorLine => {
            let cursor_line = doc.selection(view.id).primary().cursor_line(text);
            Ok(Cow::Owned((cursor_line + 1).to_string()))
        }
        Variable::CursorColumn => {
            let cursor = doc.selection(view.id).primary().cursor(text);
            let position = nelix_core::coords_at_pos(text, cursor);
            Ok(Cow::Owned((position.col + 1).to_string()))
        }
        Variable::BufferName => {
            // Note: usually we would use `Document::display_name` but we can statically borrow
            // the scratch buffer name by partially reimplementing `display_name`.
            if let Some(path) = doc.relative_path() {
                Ok(Cow::Owned(path.to_string_lossy().into_owned()))
            } else {
                Ok(Cow::Borrowed(crate::document::SCRATCH_BUFFER_NAME))
            }
        }
        Variable::FilePathAbsolute => {
            let path = match doc.path() {
                Some(path) => path.to_owned(),
                None => nelix_stdx::env::current_working_dir(),
            }
            .to_string_lossy()
            .to_string();
            Ok(Cow::Owned(path))
        }
        Variable::LineEnding => Ok(Cow::Borrowed(doc.line_ending.as_str())),
        Variable::CurrentWorkingDirectory => Ok(std::borrow::Cow::Owned(
            nelix_stdx::env::current_working_dir()
                .to_string_lossy()
                .to_string(),
        )),
        Variable::WorkspaceDirectory => Ok(std::borrow::Cow::Owned(
            nelix_loader::find_workspace()
                .0
                .to_string_lossy()
                .to_string(),
        )),
        Variable::Language => Ok(match doc.language_name() {
            Some(lang) => Cow::Owned(lang.to_owned()),
            None => Cow::Borrowed("text"),
        }),
        Variable::Selection => Ok(Cow::Owned(
            doc.selection(view.id).primary().fragment(text).to_string(),
        )),
        Variable::SelectionLineStart => {
            let start_line = doc.selection(view.id).primary().line_range(text).0;
            Ok(Cow::Owned((start_line + 1).to_string()))
        }
        Variable::SelectionLineEnd => {
            let end_line = doc.selection(view.id).primary().line_range(text).1;
            Ok(Cow::Owned((end_line + 1).to_string()))
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn placeholders_are_replaced_by_outputs() {
        let mut shell = DeferredShell::default();
        let first = shell.defer("a");
        let second = shell.defer("b");
        let outputs = ShellOutputs(vec!["é 1".into(), String::new()]);
        assert_eq!(
            outputs.fill_in(&format!("{first}0{second}{first}")),
            "é 10é 1"
        );
        assert_eq!(outputs.fill_in("0 1"), "0 1");
        assert_eq!(outputs.fill_in(""), "");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn deferred_commands_see_the_output_of_nested_ones() {
        let shell = ["sh".to_owned(), "-c".to_owned()];
        let mut deferred = DeferredShell::default();
        let inner = deferred.defer("echo inner");
        let outer = deferred.defer(&format!("echo outer {inner}"));
        let outputs = deferred.run(&shell).await.unwrap();
        assert_eq!(outputs.fill_in(&format!("--x={outer}")), "--x=outer inner");
    }
}
