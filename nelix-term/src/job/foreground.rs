//! Waiting for a program without blocking the event loop.
//!
//! Some commands need the result of a program before anything typed later makes sense: `d` after
//! `|sort<ret>` has to delete the sorted text. While such a program runs the event loop goes on,
//! and what would act on the document is held back in the order it was given, whether typed,
//! replayed by a macro or left over from a key bound to several commands.
//!
//! Commands like `:wq` wait in the same way until everything is saved. The event loop does that
//! work itself, so stopping such a wait doesn't stop the work.

use std::{
    collections::VecDeque,
    future::{Future, pending},
    io,
    time::Duration,
};

use nelix_stdx::process::{LentTerminal, ProcessGroup};
use nelix_view::{Editor, input::Event};
use tokio::{
    sync::watch,
    task::JoinSet,
    time::{Instant, Interval, MissedTickBehavior, interval_at},
};

use crate::{
    compositor::{Compositor, Context},
    ui::{EditorView, Spinner},
};

/// How long a program may run before the editor shows it. Until then nothing is drawn, so that a
/// fast program doesn't flicker, and input stays in the terminal, so that a program that wants
/// the terminal for itself gets it.
const SHOW_AFTER: Duration = Duration::from_millis(200);
const REDRAW_INTERVAL: Duration = Duration::from_millis(100);

/// Applies the result of a program.
pub type Finish = Box<dyn FnOnce(&mut Compositor, &mut Context) + Send>;
type Continuation = Box<dyn FnOnce(&mut Compositor, &mut Context)>;
type AfterWrites = Box<dyn FnOnce(&mut Compositor, &mut Context) -> anyhow::Result<()>>;

/// A wait for everything that has to be done before the editor may exit.
struct WriteWait {
    then: AfterWrites,
    /// The `:` command that waits, to name it in errors.
    command: Option<&'static str>,
    /// The first thing that failed meanwhile.
    error: Option<anyhow::Error>,
}

enum Step {
    Event(Event),
    Continue(Continuation),
    EndMacro,
}

pub enum Progress {
    Finished(anyhow::Result<Finish>),
    /// The program is still running, and it is time to draw again.
    Tick,
    /// The program has taken over the terminal.
    TerminalLent,
}

/// The program or writes that the editor is waiting for, if any, and what has to wait with it.
pub struct Foreground {
    /// Holds at most one task. Dropping it kills the program.
    task: JoinSet<anyhow::Result<Finish>>,
    /// Never set while there is a task.
    writes: Option<WriteWait>,
    label: String,
    terminal_lent: watch::Receiver<bool>,
    waiting: VecDeque<Step>,
    /// Kept while a macro runs one program after another, so that they count as one wait.
    redraw: Option<Interval>,
    /// Runs once the program is shown.
    spinner: Spinner,
}

impl Foreground {
    pub(super) fn new() -> Self {
        Self {
            task: JoinSet::new(),
            writes: None,
            label: String::new(),
            terminal_lent: watch::channel(false).1,
            waiting: VecDeque::new(),
            redraw: None,
            spinner: Spinner::default(),
        }
    }

    /// Runs `program`, described to the user as `label`, and holds back other input until it is
    /// done. The future must kill the program when it is dropped.
    pub fn start<F>(
        &mut self,
        label: String,
        program: impl FnOnce(TerminalLender) -> F + Send + 'static,
    ) where
        F: Future<Output = anyhow::Result<Finish>> + Send + 'static,
    {
        if self.is_running() {
            self.defer(move |_, cx| cx.jobs.foreground.start(label, program));
            return;
        }
        let (lender, terminal_lent) = watch::channel(false);
        self.label = label;
        self.terminal_lent = terminal_lent;
        self.show_later();
        self.task.spawn(program(TerminalLender(lender)));
    }

    /// Runs `then` once all jobs that the editor waits for before exiting and all writes are done,
    /// and holds back other input until that. If one of them fails, the error is shown instead.
    pub fn after_writes(
        &mut self,
        then: impl FnOnce(&mut Compositor, &mut Context) -> anyhow::Result<()> + 'static,
    ) {
        if self.is_running() {
            self.defer(move |_, cx| cx.jobs.foreground.after_writes(then));
            return;
        }
        self.terminal_lent = watch::channel(false).1;
        self.show_later();
        self.writes = Some(WriteWait {
            then: Box::new(then),
            command: None,
            error: None,
        });
    }

    /// Names the command that has just started to wait for writes, if it did.
    pub fn name_write_wait(&mut self, command: &'static str) {
        if let Some(wait) = &mut self.writes {
            wait.command.get_or_insert(command);
        }
    }

    /// Call this when a job or write fails, so that what waits for it doesn't happen.
    pub fn write_failed(&mut self, error: anyhow::Error) {
        if let Some(wait) = &mut self.writes {
            wait.error.get_or_insert(error);
        }
    }

    pub fn is_waiting_for_writes(&self) -> bool {
        self.writes.is_some()
    }

    /// Ends the wait for writes. Call this once they are all done.
    pub fn writes_done(&mut self) -> Option<Continuation> {
        let WriteWait {
            then,
            command,
            error,
        } = self.writes.take()?;
        Some(Box::new(move |compositor, cx| {
            let result = match error {
                Some(err) => Err(err),
                None => then(compositor, cx),
            };
            if let Err(err) = result {
                cx.editor.set_error(match command {
                    Some(command) => format!("'{command}': {err}"),
                    None => err.to_string(),
                });
            }
            EditorView::finish_edit(cx.editor);
        }))
    }

    fn show_later(&mut self) {
        self.redraw.get_or_insert_with(|| {
            let mut redraw = interval_at(Instant::now() + SHOW_AFTER, REDRAW_INTERVAL);
            redraw.set_missed_tick_behavior(MissedTickBehavior::Delay);
            redraw
        });
    }

    pub fn is_running(&self) -> bool {
        !self.task.is_empty() || self.is_waiting_for_writes()
    }

    /// Whether the user has been told that the editor is waiting.
    pub fn is_shown(&self) -> bool {
        self.is_running() && !self.spinner.is_stopped()
    }

    pub fn show(&mut self) {
        self.spinner.start();
    }

    /// Whether the editor should currently draw and read input.
    pub fn is_interactive(&self) -> bool {
        !self.is_running() || (self.is_shown() && !self.has_lent_terminal())
    }

    /// Whether the last program used the terminal, and so drew over the editor.
    pub fn has_lent_terminal(&self) -> bool {
        *self.terminal_lent.borrow()
    }

    /// What to show the user in place of the status message.
    pub fn message(&self) -> Option<String> {
        self.is_shown().then(|| {
            let frame = self.spinner.frame().unwrap_or_default();
            if self.is_waiting_for_writes() {
                format!("{frame} Saving, Esc to stop waiting")
            } else {
                format!("{frame} Running, Esc to stop: {}", self.label)
            }
        })
    }

    /// Waits for news about the program. Never returns while the editor isn't waiting.
    pub async fn progress(&mut self) -> Progress {
        let is_running = self.is_running();
        let Some(redraw) = self.redraw.as_mut().filter(|_| is_running) else {
            return pending().await;
        };
        tokio::select! {
            biased;

            Some(result) = self.task.join_next() => {
                Progress::Finished(result.unwrap_or_else(|err| Err(err.into())))
            }
            Ok(()) = self.terminal_lent.changed() => Progress::TerminalLent,
            _ = redraw.tick() => Progress::Tick,
        }
    }

    /// Handles `event` once the program is done.
    pub fn hold(&mut self, event: Event) {
        self.waiting.push_back(Step::Event(event));
    }

    /// Runs `continuation` once the program is done. Commands that run others in turn use this
    /// for the rest when one of them starts a program.
    pub fn defer(&mut self, continuation: impl FnOnce(&mut Compositor, &mut Context) + 'static) {
        self.waiting
            .push_back(Step::Continue(Box::new(continuation)));
    }

    /// Marks the innermost macro as done, after everything it still has waiting.
    pub fn end_macro(&mut self, editor: &mut Editor) {
        if self.is_running() {
            self.waiting.push_back(Step::EndMacro);
        } else {
            editor.macro_replaying.pop();
        }
    }

    /// Does what was held back, up to the next program.
    pub fn resume(compositor: &mut Compositor, cx: &mut Context) {
        // Applying the last result may have started another one.
        if cx.jobs.foreground.is_running() {
            return;
        }
        let mut waiting = std::mem::take(&mut cx.jobs.foreground.waiting);
        while !cx.editor.should_close()
            && let Some(step) = waiting.pop_front()
        {
            match step {
                Step::Event(event) => {
                    compositor.handle_event(&event, cx);
                }
                Step::Continue(continuation) => continuation(compositor, cx),
                Step::EndMacro => {
                    cx.editor.macro_replaying.pop();
                }
            }
            if cx.jobs.foreground.is_running() {
                // What this step left behind comes before what was already waiting.
                cx.jobs.foreground.waiting.append(&mut waiting);
                return;
            }
        }
        cx.jobs.foreground.reset();
    }

    /// Kills the program and forgets everything that was waiting for it, because it was meant for
    /// the text the program would have produced.
    pub fn interrupt(&mut self, editor: &mut Editor) {
        self.task = JoinSet::new();
        let was_saving = self.writes.take().is_some();
        for step in self.waiting.drain(..) {
            if matches!(step, Step::EndMacro) {
                editor.macro_replaying.pop();
            }
        }
        self.reset();
        editor.set_status(if was_saving {
            "Stopped waiting. Saving goes on in the background".to_owned()
        } else {
            format!("Stopped: {}", self.label)
        });
    }

    /// Kills the program and waits until it is gone.
    pub async fn shutdown(&mut self) {
        self.task.shutdown().await;
    }

    fn reset(&mut self) {
        self.redraw = None;
        self.spinner.stop();
    }
}

/// Lets a program that the editor waits for use the terminal.
pub struct TerminalLender(watch::Sender<bool>);

impl TerminalLender {
    /// Stops the editor from drawing and reading input until it is done waiting, and gives the
    /// terminal to `program`.
    pub fn lend(&self, program: ProcessGroup) -> io::Result<LentTerminal> {
        self.0.send_replace(true);
        program.lend_terminal().inspect_err(|_| {
            self.0.send_replace(false);
        })
    }
}
