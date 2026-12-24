//! Passing selections through shell commands.
//!
//! The editor waits for these programs with [`crate::job::Foreground`], except for
//! `:run-shell-command`, which runs in the background.

use std::{pin::pin, process::Output, time::Duration};

use nelix_core::command_line::Signature;
use nelix_stdx::process::{self, ProcessGroup};
use tokio::process::{Child, Command};

use super::{
    typed::list::{SHELL_COMPLETER, SHELL_SIGNATURE},
    *,
};
use crate::job::{Finish, TerminalLender};

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub(super) enum ShellBehavior {
    Replace,
    Ignore,
    Insert,
    Append,
}

impl ShellBehavior {
    /// Whether the program runs for each selection, with its text as input.
    fn pipes(self) -> bool {
        match self {
            Self::Replace | Self::Ignore => true,
            Self::Insert | Self::Append => false,
        }
    }
}

pub(super) fn shell_pipe(cx: &mut Context) {
    shell_prompt_for_behavior(cx, "pipe:".into(), ShellBehavior::Replace);
}

pub(super) fn shell_pipe_to(cx: &mut Context) {
    shell_prompt_for_behavior(cx, "pipe-to:".into(), ShellBehavior::Ignore);
}

pub(super) fn shell_insert_output(cx: &mut Context) {
    shell_prompt_for_behavior(cx, "insert-output:".into(), ShellBehavior::Insert);
}

pub(super) fn shell_append_output(cx: &mut Context) {
    shell_prompt_for_behavior(cx, "append-output:".into(), ShellBehavior::Append);
}

pub(super) fn shell_keep_pipe(cx: &mut Context) {
    shell_prompt(cx, "keep-pipe:".into(), |cx, args| {
        let cmd = args.join(" ");
        let shell = cx.editor.config().shell.clone();
        let target = Target::focused(cx.editor);

        cx.jobs
            .foreground
            .start(label(&cmd), |terminal| async move {
                let mut keep = Vec::with_capacity(target.selection.len());
                for range in target.selection.ranges() {
                    let input = range.slice(target.text.slice(..)).into();
                    let result = run(&shell, &cmd, Some(input), &terminal)
                        .await
                        .and_then(output_text);
                    if let Err(err) = &result {
                        log::debug!("Shell command failed: {err}");
                    }
                    keep.push(result.is_ok());
                }

                Ok(finish(move |compositor, cx| {
                    let Some((view, doc)) = target.find(compositor, cx.editor) else {
                        cx.editor.set_error(changed_message(&cmd));
                        return;
                    };
                    match keep_ranges(&target.selection, &keep) {
                        Some(selection) => doc.set_selection(view.id, selection),
                        None => cx.editor.set_error("No selections remaining"),
                    }
                }))
            });
    });
}

/// The ranges of `selection` whose entry in `keep` is set. The primary selection becomes the next
/// one that is kept, or the last.
fn keep_ranges(selection: &Selection, keep: &[bool]) -> Option<Selection> {
    let mut ranges = SmallVec::with_capacity(selection.len());
    let mut primary = None;
    for (i, (range, keep)) in selection.ranges().iter().zip(keep).enumerate() {
        if *keep {
            if i >= selection.primary_index() && primary.is_none() {
                primary = Some(ranges.len());
            }
            ranges.push(*range);
        }
    }
    let last = ranges.len().checked_sub(1)?;
    Some(Selection::new(ranges, primary.unwrap_or(last)))
}

/// The text and selection that a program was started for.
struct Target {
    doc: DocumentId,
    view: ViewId,
    version: i32,
    text: Rope,
    selection: Selection,
}

impl Target {
    fn focused(editor: &Editor) -> Self {
        let (view, doc) = current_ref!(editor);
        Self {
            doc: doc.id(),
            view: view.id,
            version: doc.version(),
            text: doc.text().clone(),
            selection: doc.selection(view.id).clone(),
        }
    }

    /// The view and document, unless the document has changed or is no longer shown there.
    /// Language servers, among others, can cause that while the program runs.
    fn find<'a>(
        &self,
        compositor: &mut Compositor,
        editor: &'a mut Editor,
    ) -> Option<(&'a mut View, &'a mut Document)> {
        // A completion that was requested earlier may have opened. It relies on the text and undo
        // history staying as they are.
        if let Some(editor_view) = compositor.find::<ui::EditorView>() {
            editor_view.clear_completion(editor);
        }
        if !editor.tree.contains(self.view) {
            return None;
        }
        let view = editor.tree.get_mut(self.view);
        let doc = editor.documents.get_mut(&self.doc)?;
        (view.doc == self.doc && doc.version() == self.version).then_some((view, doc))
    }
}

fn changed_message(cmd: &str) -> String {
    format!(
        "The buffer changed meanwhile, so the result was discarded: {}",
        label(cmd)
    )
}

/// `cmd` on one line, for messages.
fn label(cmd: &str) -> String {
    cmd.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn command(shell: &[String], cmd: &str, has_input: bool) -> anyhow::Result<Command> {
    use std::process::Stdio;

    let Some((program, args)) = shell.split_first() else {
        bail!("No shell set");
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .arg(cmd)
        .stdin(if has_input || cfg!(windows) {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

fn spawn(mut command: Command) -> anyhow::Result<Child> {
    command.spawn().map_err(|err| {
        log::error!("Failed to start shell: {err}");
        err.into()
    })
}

/// Passes `input` to the program and collects its output.
async fn communicate(mut child: Child, input: Option<Rope>) -> std::io::Result<Output> {
    let stdin = child.stdin.take();
    let write_input = async move {
        if let (Some(mut stdin), Some(input)) = (stdin, input) {
            // This fails if the program exits without reading everything, which is up to it.
            let result =
                nelix_view::document::to_writer(&mut stdin, (encoding::UTF_8, false), &input).await;
            if let Err(err) = result {
                log::debug!("Shell command did not read all input: {err}");
            }
        }
        // `stdin` is closed here. Leave it to the output to end the wait.
        std::future::pending().await
    };
    tokio::select! {
        output = child.wait_with_output() => output,
        () = write_input => unreachable!("the future above never completes"),
    }
}

/// Runs a shell command that the editor waits for. Dropping the future kills it and everything it
/// started.
async fn run(
    shell: &[String],
    cmd: &str,
    input: Option<Rope>,
    terminal: &TerminalLender,
) -> anyhow::Result<Output> {
    struct KillOnDrop(Option<ProcessGroup>);

    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            if let Some(group) = self.0 {
                group.kill();
            }
        }
    }

    let mut command = command(shell, cmd, input.is_some())?;
    command.kill_on_drop(true);
    process::lead_new_group(command.as_std_mut());
    let child = spawn(command)?;

    let group = child.id().and_then(ProcessGroup::led_by);
    let mut output = pin!(communicate(child, input));
    // Declared after `output`, so that the group is killed while its leader still exists, and the
    // terminal is taken back before that.
    let mut kill_on_drop = KillOnDrop(group);
    let mut lent_terminal = None;

    let mut check_after = Duration::from_millis(5);
    loop {
        tokio::select! {
            output = &mut output => {
                // What it left running is meant to outlive it.
                kill_on_drop.0 = None;
                return Ok(output?);
            }
            _ = tokio::time::sleep(check_after) => {}
        }
        check_after = (check_after * 2).min(Duration::from_millis(100));

        // Programs like `fzf` use the terminal directly.
        if let Some(group) = group.filter(ProcessGroup::is_stopped) {
            // Take it back before lending it again, to remember the right owner.
            drop(lent_terminal.take());
            lent_terminal = terminal
                .lend(group)
                .inspect_err(|err| log::warn!("Cannot give the terminal to `{cmd}`: {err}"))
                .ok();
        }
    }
}

/// Tells the compiler the signature of the closure `apply`.
fn finish(
    apply: impl FnOnce(&mut Compositor, &mut compositor::Context) + Send + 'static,
) -> Finish {
    Box::new(apply)
}

/// Runs a shell command that the editor doesn't wait for.
pub(super) async fn run_in_background(shell: &[String], cmd: &str) -> anyhow::Result<Tendril> {
    let child = spawn(command(shell, cmd, false)?)?;
    output_text(communicate(child, None).await?)
}

fn output_text(output: Output) -> anyhow::Result<Tendril> {
    let output = if !output.status.success() {
        if output.stderr.is_empty() {
            match output.status.code() {
                Some(exit_code) => bail!("Shell command failed: status {}", exit_code),
                None => bail!("Shell command failed"),
            }
        }
        String::from_utf8_lossy(&output.stderr)
        // Prioritize `stderr` output over `stdout`
    } else if !output.stderr.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        log::debug!("Command printed to stderr: {stderr}");
        stderr
    } else {
        String::from_utf8_lossy(&output.stdout)
    };

    Ok(Tendril::from(output))
}

pub(super) fn shell(cx: &mut compositor::Context, cmd: &str, behavior: ShellBehavior) {
    let shell = cx.editor.config().shell.clone();
    let line_ending = doc!(cx.editor).line_ending;
    let target = Target::focused(cx.editor);
    let cmd = cmd.to_owned();

    cx.jobs
        .foreground
        .start(label(&cmd), move |terminal| async move {
            let mut outputs: Vec<Tendril> = Vec::with_capacity(target.selection.len());
            for range in target.selection.ranges() {
                if !behavior.pipes()
                    && let Some(output) = outputs.first()
                {
                    outputs.push(output.clone());
                    continue;
                }
                let input = range.slice(target.text.slice(..));
                let output = run(
                    &shell,
                    &cmd,
                    behavior.pipes().then(|| input.into()),
                    &terminal,
                )
                .await?;
                let mut output = output_text(output)?;
                if !input.ends_with("\n") && output.ends_with('\n') {
                    output.pop();
                    if output.ends_with('\r') {
                        output.pop();
                    }
                }
                outputs.push(Tendril::from(
                    LINE_ENDING_REGEX
                        .replace_all(&output, line_ending.as_str())
                        .as_ref(),
                ));
            }
            let transaction =
                output_transaction(&target.text, &target.selection, outputs, behavior);

            Ok(finish(move |compositor, cx| {
                let Some(transaction) = transaction else {
                    return;
                };
                let scrolloff = cx.editor.config().scrolloff;
                let Some((view, doc)) = target.find(compositor, cx.editor) else {
                    cx.editor.set_error(changed_message(&cmd));
                    return;
                };
                doc.apply(&transaction, view.id);
                doc.append_changes_to_history(view);

                // after replace cursor may be out of bounds, do this to
                // make sure cursor is in view and update scroll as well
                view.ensure_cursor_in_view(doc, scrolloff);
            }))
        });
}

/// Puts the output for each range where `behavior` says, and selects it. `None` if the output is
/// ignored.
fn output_transaction(
    text: &Rope,
    selection: &Selection,
    outputs: Vec<Tendril>,
    behavior: ShellBehavior,
) -> Option<Transaction> {
    let mut changes = Vec::with_capacity(selection.len());
    let mut ranges = SmallVec::with_capacity(selection.len());
    let mut offset = 0isize;

    for (range, output) in selection.ranges().iter().zip(outputs) {
        let output_len = output.chars().count();

        let (from, to, deleted_len) = match behavior {
            ShellBehavior::Replace => (range.from(), range.to(), range.len()),
            ShellBehavior::Insert => (range.from(), range.from(), 0),
            ShellBehavior::Append => (range.to(), range.to(), 0),
            ShellBehavior::Ignore => return None,
        };

        // These `usize`s cannot underflow because selection ranges cannot overlap.
        let anchor = to
            .checked_add_signed(offset)
            .expect("Selection ranges cannot overlap")
            .checked_sub(deleted_len)
            .expect("Selection ranges cannot overlap");
        let new_range = Range::new(anchor, anchor + output_len).with_direction(range.direction());
        ranges.push(new_range);
        offset = offset
            .checked_add_unsigned(output_len)
            .expect("Selection ranges cannot overlap")
            .checked_sub_unsigned(deleted_len)
            .expect("Selection ranges cannot overlap");

        changes.push((from, to, Some(output)));
    }

    Some(
        Transaction::change(text, changes.into_iter())
            .with_selection(Selection::new(ranges, selection.primary_index())),
    )
}

/// Expands the arguments in `input` and passes them to `then`.
///
/// If there are shell expansions, this returns after starting the first one, and `then` runs once
/// they are all done. Its error is then shown to the user.
pub(super) fn with_expanded_args<F>(
    cx: &mut compositor::Context,
    input: String,
    signature: Signature,
    then: F,
) -> anyhow::Result<()>
where
    F: FnOnce(&mut compositor::Context, anyhow::Result<Args>) -> anyhow::Result<()>
        + Send
        + 'static,
{
    expand_with_outputs(cx, input, signature, Vec::new(), then)
}

/// Expands `input` from the start, given the output of its first shell expansions.
fn expand_with_outputs<F>(
    cx: &mut compositor::Context,
    input: String,
    signature: Signature,
    mut outputs: Vec<String>,
    then: F,
) -> anyhow::Result<()>
where
    F: FnOnce(&mut compositor::Context, anyhow::Result<Args>) -> anyhow::Result<()>
        + Send
        + 'static,
{
    let mut known = outputs.iter();
    let mut missing = None;
    let args = Args::parse(&input, signature, true, |token| {
        expansion::expand(cx.editor, token, &mut |cmd| match known.next() {
            Some(output) => Ok(output.clone()),
            None => {
                missing = Some(cmd.to_owned());
                bail!("the output of `{cmd}` is not known yet")
            }
        })
        .map_err(|err| err.into())
    });
    let Some(cmd) = missing else {
        let args = args.map_err(|err| anyhow!("{err}"));
        return then(cx, args);
    };
    drop(args);

    let shell = cx.editor.config().shell.clone();
    let register = cx.editor.selected_register;
    cx.jobs
        .foreground
        .start(label(&cmd), move |terminal| async move {
            let output = run(&shell, &cmd, None, &terminal).await;
            Ok(finish(move |_, cx| {
                cx.editor.selected_register = register;
                let result = match output {
                    Ok(output) => {
                        outputs.push(expansion::shell_output(&cmd, &output));
                        expand_with_outputs(cx, input, signature, outputs, then)
                    }
                    Err(err) => then(cx, Err(anyhow!("Failed to start shell: {err}"))),
                };
                cx.editor.selected_register = None;
                if let Err(err) = result {
                    cx.editor.set_error(err.to_string());
                }
                ui::EditorView::finish_edit(cx.editor);
            }))
        });
    Ok(())
}

pub(super) fn shell_prompt<F>(cx: &mut Context, prompt: Cow<'static, str>, callback_fn: F)
where
    F: Fn(&mut compositor::Context, Args) + Copy + Send + 'static,
{
    ui::prompt(
        cx,
        prompt,
        Some('|'),
        |editor, input| complete_command_args(editor, SHELL_SIGNATURE, &SHELL_COMPLETER, input, 0),
        move |cx, input, event| {
            if event != PromptEvent::Validate || input.is_empty() {
                return;
            }
            let result =
                with_expanded_args(cx, input.to_owned(), SHELL_SIGNATURE, move |cx, args| {
                    callback_fn(cx, args?);
                    Ok(())
                });
            if let Err(err) = result {
                cx.editor.set_error(err.to_string());
            }
        },
    );
}

pub(super) fn shell_prompt_for_behavior(
    cx: &mut Context,
    prompt: Cow<'static, str>,
    behavior: ShellBehavior,
) {
    shell_prompt(cx, prompt, move |cx, args| {
        shell(cx, args.join(" ").as_str(), behavior)
    })
}

#[cfg(test)]
mod test {
    use super::*;

    fn selection(ranges: &[(usize, usize)], primary: usize) -> Selection {
        let ranges = ranges.iter().map(|&(a, h)| Range::new(a, h)).collect();
        Selection::new(ranges, primary)
    }

    fn apply(behavior: ShellBehavior, outputs: [&str; 2]) -> Option<(String, Selection)> {
        let mut text = Rope::from("añb cd");
        // The second range is backwards.
        let selection = selection(&[(0, 3), (6, 4)], 1);
        let outputs = outputs.into_iter().map(Tendril::from).collect();
        let transaction = output_transaction(&text, &selection, outputs, behavior)?;
        assert!(transaction.apply(&mut text));
        Some((text.to_string(), transaction.selection()?.clone()))
    }

    #[test]
    fn output_is_placed_and_selected_for_each_range() {
        assert_eq!(
            apply(ShellBehavior::Replace, ["é", "12345"]),
            Some(("é 12345".into(), selection(&[(0, 1), (7, 2)], 1)))
        );
        assert_eq!(
            apply(ShellBehavior::Insert, ["x", "yy"]),
            Some(("xañb yycd".into(), selection(&[(0, 1), (7, 5)], 1)))
        );
        assert_eq!(
            apply(ShellBehavior::Append, ["x", "yy"]),
            Some(("añbx cdyy".into(), selection(&[(3, 4), (9, 7)], 1)))
        );
        assert_eq!(apply(ShellBehavior::Ignore, ["x", "yy"]), None);
    }

    #[test]
    fn dropped_ranges_pass_the_primary_selection_on() {
        let before = selection(&[(0, 1), (2, 3), (4, 5)], 1);
        assert_eq!(
            keep_ranges(&before, &[true, false, true]),
            Some(selection(&[(0, 1), (4, 5)], 1))
        );
        assert_eq!(
            keep_ranges(&before, &[true, false, false]),
            Some(selection(&[(0, 1)], 0))
        );
        assert_eq!(keep_ranges(&before, &[false; 3]), None);
    }
}
