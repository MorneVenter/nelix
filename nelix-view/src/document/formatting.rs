//! Formatting a document with an external formatter, a language server or indent queries.

use std::{borrow::Cow, fmt::Display};

use futures_util::{FutureExt, future::BoxFuture};
use nelix_core::{
    Rope, Transaction, command_line::Token, encoding, indent::IndentStyle,
    syntax::config::LanguageServerFeature,
};
use nelix_lsp::lsp;

use super::{Document, to_writer};
use crate::{Editor, expansion};

/// How long saving waits for the formatter. A hanging formatter must not keep the editor open.
const AUTO_FORMAT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Clone, Debug)]
pub enum FormatterError {
    SpawningFailed {
        command: String,
        error: std::io::ErrorKind,
    },
    BrokenStdin,
    WaitForOutputFailed,
    InvalidUtf8Output,
    NonZeroExitStatus(Option<String>),
    TimedOut,
    ExpansionFailed(String),
}

impl std::error::Error for FormatterError {}

impl Display for FormatterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SpawningFailed { command, error } => {
                write!(f, "Failed to spawn formatter {}: {:?}", command, error)
            }
            Self::BrokenStdin => write!(f, "Could not write to formatter stdin"),
            Self::WaitForOutputFailed => write!(f, "Waiting for formatter output failed"),
            Self::InvalidUtf8Output => write!(f, "Invalid UTF-8 formatter output"),
            Self::NonZeroExitStatus(Some(output)) => write!(f, "Formatter error: {}", output),
            Self::NonZeroExitStatus(None) => {
                write!(f, "Formatter exited with non zero exit status")
            }
            Self::TimedOut => write!(f, "Formatter took too long"),
            Self::ExpansionFailed(err) => {
                write!(f, "Failed to expand formatter arguments: {err}")
            }
        }
    }
}

impl Document {
    /// The same as [`format`], but only returns formatting changes if auto-formatting
    /// is configured. It gives up after `AUTO_FORMAT_TIMEOUT`, because saving waits for it.
    pub fn auto_format(
        &self,
        editor: &Editor,
    ) -> Option<BoxFuture<'static, Result<Transaction, FormatterError>>> {
        if self.language_config()?.auto_format {
            let format = self.format_with(editor, false)?;
            Some(
                async move {
                    tokio::time::timeout(AUTO_FORMAT_TIMEOUT, format)
                        .await
                        .unwrap_or(Err(FormatterError::TimedOut))
                }
                .boxed(),
            )
        } else {
            None
        }
    }

    /// If supported, returns the changes that should be applied to this document in order
    /// to format it nicely.
    // We can't use anyhow::Result here since the output of the future has to be
    // clonable to be used as shared future. So use a custom error type.
    pub fn format(
        &self,
        editor: &Editor,
    ) -> Option<BoxFuture<'static, Result<Transaction, FormatterError>>> {
        self.format_with(editor, true)
    }

    /// Like [`Document::format`], but without a formatter the document is only re-indented if
    /// `reindent` is set. Formatting on save doesn't re-indent.
    fn format_with(
        &self,
        editor: &Editor,
        reindent: bool,
    ) -> Option<BoxFuture<'static, Result<Transaction, FormatterError>>> {
        if let Some((fmt_cmd, fmt_args)) = self
            .language_config()
            .and_then(|c| c.formatter.as_ref())
            .and_then(|formatter| {
                Some((
                    nelix_loader::tools::which(&formatter.command).ok()?,
                    &formatter.args,
                ))
            })
        {
            log::debug!(
                "formatting '{}' with command '{}', args {fmt_args:?}",
                self.display_name(),
                fmt_cmd.display(),
            );
            use std::process::Stdio;
            let text = self.text().clone();

            let mut process = tokio::process::Command::new(&fmt_cmd);

            if let Some(doc_dir) = self.path.as_ref().and_then(|path| path.parent()) {
                process.current_dir(doc_dir);
            }

            let mut shell = expansion::DeferredShell::default();
            let args = match fmt_args
                .iter()
                .map(|content| {
                    expansion::expand(editor, Token::expand(content), &mut |cmd| {
                        Ok(shell.defer(cmd))
                    })
                    .map(Cow::into_owned)
                })
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(args) => args,
                Err(err) => {
                    log::error!("Failed to expand formatter arguments: {err}");
                    return None;
                }
            };

            process
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);

            let shell_config = editor.config().shell.clone();
            let formatting_future = async move {
                let outputs = shell.run(&shell_config).await.map_err(|err| {
                    log::error!("Failed to expand formatter arguments: {err}");
                    FormatterError::ExpansionFailed(err.to_string())
                })?;
                process.args(args.iter().map(|arg| outputs.fill_in(arg)));
                let mut process = process
                    .spawn()
                    .map_err(|e| FormatterError::SpawningFailed {
                        command: fmt_cmd.to_string_lossy().into(),
                        error: e.kind(),
                    })?;

                let mut stdin = process.stdin.take().ok_or(FormatterError::BrokenStdin)?;
                let input_text = text.clone();
                let input_task = tokio::spawn(async move {
                    to_writer(&mut stdin, (encoding::UTF_8, false), &input_text).await
                    // Note that `stdin` is dropped here, causing the pipe to close. This can
                    // avoid a deadlock with `wait_with_output` below if the process is waiting on
                    // stdin to close before exiting.
                });
                let (input_result, output_result) = tokio::join! {
                    input_task,
                    process.wait_with_output(),
                };
                let _ = input_result.map_err(|_| FormatterError::BrokenStdin)?;
                let output = output_result.map_err(|_| FormatterError::WaitForOutputFailed)?;

                if !output.status.success() {
                    if !output.stderr.is_empty() {
                        let err = String::from_utf8_lossy(&output.stderr).to_string();
                        log::error!("Formatter error: {}", err);
                        return Err(FormatterError::NonZeroExitStatus(Some(err)));
                    }

                    return Err(FormatterError::NonZeroExitStatus(None));
                } else if !output.stderr.is_empty() {
                    log::debug!(
                        "Formatter printed to stderr: {}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                }

                let str = std::str::from_utf8(&output.stdout)
                    .map_err(|_| FormatterError::InvalidUtf8Output)?;

                Ok(nelix_core::diff::compare_ropes(&text, &Rope::from(str)))
            };
            return Some(formatting_future.boxed());
        };

        let text = self.text.clone();
        if let Some(language_server) = self
            .language_servers_with_feature(LanguageServerFeature::Format)
            .next()
        {
            let offset_encoding = language_server.offset_encoding();
            if let Some(request) = language_server.text_document_formatting(
                self.identifier(),
                lsp::FormattingOptions {
                    tab_size: self.tab_width() as u32,
                    insert_spaces: matches!(self.indent_style, IndentStyle::Spaces(_)),
                    ..Default::default()
                },
                None,
            ) {
                let fut = async move {
                    let edits = request
                        .await
                        .unwrap_or_else(|e| {
                            log::warn!("LSP formatting failed: {}", e);
                            Default::default()
                        })
                        .unwrap_or_default();
                    Ok(nelix_lsp::util::generate_transaction_from_edits(
                        &text,
                        edits,
                        offset_encoding,
                    ))
                };
                return Some(fut.boxed());
            }
        }

        if !reindent {
            return None;
        }
        // Without a formatter, fix the indentation using the indent query.
        let syntax = self.syntax()?;
        let loader = self.syn_loader.load_full();
        let query = loader.indent_query(syntax.root_language())?;
        let changes = nelix_core::indent::treesitter_format_changes(
            query,
            syntax,
            &loader,
            &self.indent_style,
            self.tab_width(),
            text.slice(..),
        );
        let transaction = nelix_core::Transaction::change(&text, changes.into_iter());
        Some(async move { Ok(transaction) }.boxed())
    }
}
