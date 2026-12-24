use crate::editor::{Action, Breakpoint};
use crate::{Align, Editor, align_view};
use anyhow::bail;
use dap::requests::DisconnectArguments;
use dap::requests::ThreadsArguments;
use futures_util::{FutureExt, future::join_all};
use log::{error, warn};
use nelix_core::{Selection, syntax::config::DebugAdapterConfig};
use nelix_dap::{
    self as dap, Client, ConnectionType, Epoch, Payload, Request, SourceBreakpoint, ThreadId,
    registry::DebugAdapterId,
};
use nelix_lsp::{OffsetEncoding, lsp, util::lsp_pos_to_pos};
use serde_json::{Value, json};
use std::{
    fmt::{self, Write},
    future::Future,
    net::SocketAddr,
    path::{Path, PathBuf},
};

#[macro_export]
macro_rules! debugger {
    ($editor:expr) => {{
        let Some(debugger) = $editor.debug_adapters.get_active_client_mut() else {
            return;
        };
        debugger
    }};
}

// general utils:
pub fn dap_pos_to_pos(doc: &nelix_core::Rope, line: usize, column: usize) -> Option<usize> {
    // 1-indexing to 0 indexing
    // Debuggers send 0 for an unknown line.
    let line = line.checked_sub(1)?;
    if line > doc.len_lines() {
        return None;
    }
    // Like language servers by default, debuggers count columns in UTF-16 code units.
    let position = lsp::Position {
        line: u32::try_from(line).ok()?,
        character: u32::try_from(column.saturating_sub(1)).unwrap_or(u32::MAX),
    };
    lsp_pos_to_pos(doc, position, OffsetEncoding::Utf16)
}

/// Applies the reply to a request that was made to a debug adapter.
pub struct DebuggerReply(Box<dyn FnOnce(&mut Editor) + Send>);

impl DebuggerReply {
    pub fn apply(self, editor: &mut Editor) {
        (self.0)(editor)
    }
}

impl fmt::Debug for DebuggerReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DebuggerReply")
    }
}

impl Editor {
    /// Waits for `reply` in the background, and then calls `apply` with it on the main loop.
    /// Does nothing if `epoch` is over by then.
    pub fn on_debugger_reply<T: Send + 'static>(
        &self,
        epoch: Epoch,
        reply: impl Future<Output = T> + Send + 'static,
        apply: impl FnOnce(&mut Editor, T) + Send + 'static,
    ) {
        self.when_ready(reply, move |editor, reply| {
            if editor.debug_adapters.client_in(&epoch).is_some() {
                apply(editor, reply);
            }
        });
    }

    fn when_ready<T: Send + 'static>(
        &self,
        future: impl Future<Output = T> + Send + 'static,
        apply: impl FnOnce(&mut Editor, T) + Send + 'static,
    ) {
        let replies = self.debugger_replies.0.clone();
        tokio::spawn(async move {
            let result = future.await;
            // This fails only when the editor is closing.
            let _ = replies.send(DebuggerReply(Box::new(move |editor| apply(editor, result))));
        });
    }

    /// Starts a debug adapter, or connects to one at `socket`, and passes it to `then`. Does
    /// nothing more if starting it is cancelled.
    pub fn start_debugger(
        &mut self,
        socket: Option<SocketAddr>,
        config: DebugAdapterConfig,
        then: impl FnOnce(&mut Editor, dap::Result<DebugAdapterId>) + Send + 'static,
    ) {
        let (id, start) = self.debug_adapters.start_client(socket, config);
        self.when_ready(start, move |editor, started| match started {
            Ok(started) => {
                if editor.debug_adapters.finish_start(started).is_some() {
                    then(editor, Ok(id));
                }
            }
            Err(err) => {
                if editor.debug_adapters.remove_client(id) {
                    then(editor, Err(err));
                }
            }
        });
    }
}

/// Makes `thread_id` the current thread and goes to where it stopped. Does nothing if there is
/// already a current thread, unless `force` is set. Returns whether it did anything.
pub fn select_thread_id(
    editor: &mut Editor,
    client: DebugAdapterId,
    thread_id: ThreadId,
    force: bool,
) -> bool {
    let Some(debugger) = editor.debug_adapters.get_client_mut(client) else {
        return false;
    };

    if !force && debugger.thread_id.is_some() {
        return false;
    }

    debugger.thread_id = Some(thread_id);
    debugger.active_frame = Some(0);
    fetch_stack_trace(editor, client, thread_id, move |editor| {
        let Some(debugger) = editor.debug_adapters.get_client(client) else {
            return;
        };
        // The user may have switched to another thread or frame since.
        if debugger.thread_id == Some(thread_id)
            && debugger.active_frame == Some(0)
            && let Some(frame) = debugger.current_stack_frame().cloned()
        {
            jump_to_stack_frame(editor, &frame);
        }
    });
    true
}

/// Requests the stack of a stopped thread, and calls `then` once it is stored. Does nothing more
/// if the thread has resumed by then.
fn fetch_stack_trace(
    editor: &Editor,
    client: DebugAdapterId,
    thread_id: ThreadId,
    then: impl FnOnce(&mut Editor) + Send + 'static,
) {
    let Some(debugger) = editor.debug_adapters.get_client(client) else {
        return;
    };
    let epoch = debugger.thread_epoch(thread_id);
    let reply = debugger.stack_trace(thread_id);
    editor.on_debugger_reply(epoch, reply, move |editor, frames| match frames {
        Ok(frames) => {
            if let Some(debugger) = editor.debug_adapters.get_client_mut(client) {
                debugger.stack_frames.insert(thread_id, frames);
                then(editor);
            }
        }
        Err(err) => warn!("Failed to get the stack of thread {thread_id}: {err}"),
    });
}

pub fn jump_to_stack_frame(editor: &mut Editor, frame: &nelix_dap::StackFrame) {
    let path = if let Some(nelix_dap::Source {
        path: Some(ref path),
        ..
    }) = frame.source
    {
        path.clone()
    } else {
        return;
    };

    if let Err(e) = editor.open(&path, Action::Replace) {
        editor.set_error(format!("Unable to jump to stack frame: {}", e));
        return;
    }

    let (view, doc) = current!(editor);

    let text_end = doc.text().len_chars().saturating_sub(1);
    let start = dap_pos_to_pos(doc.text(), frame.line, frame.column).unwrap_or(0);
    let end = frame
        .end_line
        .and_then(|end_line| dap_pos_to_pos(doc.text(), end_line, frame.end_column.unwrap_or(0)))
        .unwrap_or(start);

    let selection = Selection::single(start.min(text_end), end.min(text_end));
    doc.set_selection(view.id, selection);
    align_view(doc, view, Align::Center);
}

/// Sends the breakpoints in the file at `path` to a debugger, and updates them from its reply.
pub fn breakpoints_changed(
    editor: &mut Editor,
    client: DebugAdapterId,
    path: PathBuf,
) -> Result<(), anyhow::Error> {
    let Some(debugger) = editor.debug_adapters.get_client(client) else {
        return Ok(());
    };
    let breakpoints = editor.breakpoints.get(&path).map_or(&[][..], Vec::as_slice);
    let (sent, reply) = send_breakpoints(debugger, path.clone(), breakpoints)?;
    editor.on_debugger_reply(debugger.epoch(), reply, move |editor, reply| match reply {
        Ok(reply) => update_breakpoints(editor, &path, &sent, reply),
        Err(err) => editor.set_error(format!("Failed to set breakpoints: {err}")),
    });
    Ok(())
}

type BreakpointsReply = dap::Result<Option<Vec<dap::Breakpoint>>>;

fn send_breakpoints(
    debugger: &Client,
    path: PathBuf,
    breakpoints: &[Breakpoint],
) -> Result<
    (
        Vec<SourceBreakpoint>,
        impl Future<Output = BreakpointsReply> + use<>,
    ),
    anyhow::Error,
> {
    if let Some(caps) = debugger.caps.as_ref() {
        if breakpoints.iter().any(|b| b.condition.is_some())
            && !caps.supports_conditional_breakpoints.unwrap_or_default()
        {
            bail!("Can't edit breakpoint: debugger does not support conditional breakpoints")
        }
        if breakpoints.iter().any(|b| b.hit_condition.is_some())
            && !caps
                .supports_hit_conditional_breakpoints
                .unwrap_or_default()
        {
            bail!("Can't edit breakpoint: debugger does not support hit conditional breakpoints")
        }
        if breakpoints.iter().any(|b| b.log_message.is_some())
            && !caps.supports_log_points.unwrap_or_default()
        {
            bail!("Can't edit breakpoint: debugger does not support logpoints")
        }
    }
    let sent = source_breakpoints(breakpoints);
    let reply = debugger.set_breakpoints(path, sent.clone());
    Ok((sent, reply))
}

fn source_breakpoints(breakpoints: &[Breakpoint]) -> Vec<SourceBreakpoint> {
    breakpoints
        .iter()
        .map(|breakpoint| SourceBreakpoint {
            line: breakpoint.line + 1, // convert from 0-indexing to 1-indexing (TODO: could set debugger to 0-indexing on init)
            column: breakpoint.column,
            condition: breakpoint.condition.clone(),
            hit_condition: breakpoint.hit_condition.clone(),
            log_message: breakpoint.log_message.clone(),
        })
        .collect()
}

/// Applies the reply to `sent`, the breakpoints in the file at `path` when the request was made.
/// If they have changed since, the reply to the request for that change follows.
fn update_breakpoints(
    editor: &mut Editor,
    path: &Path,
    sent: &[SourceBreakpoint],
    reply: Option<Vec<dap::Breakpoint>>,
) {
    let (Some(breakpoints), Some(reply)) = (editor.breakpoints.get_mut(path), reply) else {
        return;
    };
    if source_breakpoints(breakpoints) != sent {
        return;
    }
    for (breakpoint, dap_breakpoint) in breakpoints.iter_mut().zip(reply) {
        breakpoint.id = dap_breakpoint.id;
        breakpoint.verified = dap_breakpoint.verified;
        breakpoint.message = dap_breakpoint.message;
        // TODO: handle breakpoint.message
        // TODO: verify source matches
        if let Some(line) = dap_breakpoint.line {
            breakpoint.line = line.saturating_sub(1); // convert to 0-indexing
        }
        // TODO: no unwrap
        breakpoint.column = dap_breakpoint.column;
        // TODO: verify end_linef/col instruction reference, offset
    }
}

impl Editor {
    pub fn handle_debugger_message(
        &mut self,
        id: DebugAdapterId,
        payload: nelix_dap::Payload,
    ) -> bool {
        use nelix_dap::{Event, events};

        match payload {
            Payload::Event(event) => {
                let event = match Event::parse(&event.event, event.body) {
                    Ok(event) => event,
                    Err(dap::Error::Unhandled) => {
                        log::info!("Discarding unknown DAP event '{}'", event.event);
                        return false;
                    }
                    Err(err) => {
                        log::warn!("Discarding invalid DAP event '{}': {err}", event.event);
                        return false;
                    }
                };
                match event {
                    Event::Stopped(events::StoppedBody {
                        thread_id,
                        description,
                        text,
                        reason,
                        all_threads_stopped,
                        ..
                    }) => {
                        let debugger = match self.debug_adapters.get_client_mut(id) {
                            Some(debugger) => debugger,
                            None => return false,
                        };

                        let all_threads_stopped = all_threads_stopped.unwrap_or_default();

                        // A thread that stops again has resumed, even if the reply that says so
                        // hasn't been applied yet.
                        if thread_id.is_some() && debugger.thread_id == thread_id {
                            debugger.resume_application();
                        }
                        debugger.thread_changed(thread_id.filter(|_| !all_threads_stopped));

                        if all_threads_stopped {
                            let current = thread_id.unwrap_or_default();
                            let epoch = debugger.thread_epoch(current);
                            let reply = debugger
                                .request::<dap::requests::Threads>(Some(ThreadsArguments {}));
                            self.on_debugger_reply(epoch, reply, move |editor, reply| {
                                let threads = match reply {
                                    Ok(reply) => reply.threads,
                                    Err(err) => {
                                        warn!("Failed to get the threads: {err}");
                                        return;
                                    }
                                };
                                let selected = select_thread_id(editor, id, current, false);
                                for thread in threads {
                                    if !selected || thread.id != current {
                                        fetch_stack_trace(editor, id, thread.id, |_| ());
                                    }
                                }
                            });
                        } else if let Some(thread_id) = thread_id {
                            debugger.thread_states.insert(thread_id, reason.clone()); // TODO: dap uses "type" || "reason" here

                            // whichever thread stops is made "current" (if no previously selected thread).
                            if !select_thread_id(self, id, thread_id, false) {
                                fetch_stack_trace(self, id, thread_id, |_| ());
                            }
                        }

                        let scope = match thread_id {
                            Some(id) => format!("Thread {}", id),
                            None => "Target".to_owned(),
                        };

                        let mut status = format!("{} stopped because of {}", scope, reason);
                        if let Some(desc) = description {
                            write!(status, " {}", desc).unwrap();
                        }
                        if let Some(text) = text {
                            write!(status, " {}", text).unwrap();
                        }
                        if all_threads_stopped {
                            status.push_str(" (all threads stopped)");
                        }

                        self.set_status(status);
                    }
                    Event::Continued(events::ContinuedBody {
                        thread_id,
                        all_threads_continued,
                    }) => {
                        let debugger = match self.debug_adapters.get_client_mut(id) {
                            Some(debugger) => debugger,
                            None => return false,
                        };

                        debugger
                            .thread_states
                            .insert(thread_id, "running".to_owned());
                        let all_threads = all_threads_continued.unwrap_or_default();
                        debugger.thread_changed((!all_threads).then_some(thread_id));
                        if debugger.thread_id == Some(thread_id) {
                            debugger.resume_application();
                        }
                    }
                    Event::Thread(thread) => {
                        self.set_status(format!("Thread {}: {}", thread.thread_id, thread.reason));
                    }
                    Event::Breakpoint(events::BreakpointBody { reason, breakpoint }) => {
                        match &reason[..] {
                            "new" => {
                                if let Some(source) = breakpoint.source {
                                    let Some(path) = source.path else {
                                        warn!("DAP breakpoint event missing source path");
                                        return false;
                                    };
                                    let Some(line) = breakpoint.line else {
                                        warn!("DAP breakpoint event missing line");
                                        return false;
                                    };
                                    self.breakpoints.entry(path).or_default().push(Breakpoint {
                                        id: breakpoint.id,
                                        verified: breakpoint.verified,
                                        message: breakpoint.message.clone(),
                                        line: line.saturating_sub(1),
                                        column: breakpoint.column,
                                        ..Default::default()
                                    });
                                    if let Some(message) = &breakpoint.message {
                                        self.set_status(format!("Breakpoint: {}", message));
                                    }
                                }
                            }
                            "changed" => {
                                let Some(id) = breakpoint.id else {
                                    warn!("DAP breakpoint event missing id");
                                    return false;
                                };
                                if let Some(source) = &breakpoint.source
                                    && source.path.is_none()
                                {
                                    warn!("DAP breakpoint event missing source path");
                                }
                                if breakpoint.line.is_none() {
                                    warn!("DAP breakpoint event missing line");
                                }
                                for breakpoints in self.breakpoints.values_mut() {
                                    if let Some(i) =
                                        breakpoints.iter().position(|b| b.id == Some(id))
                                    {
                                        breakpoints[i].verified = breakpoint.verified;
                                        breakpoints[i].message = breakpoint
                                            .message
                                            .clone()
                                            .or_else(|| breakpoints[i].message.take());
                                        breakpoints[i].line =
                                            breakpoint.line.map_or(breakpoints[i].line, |line| {
                                                line.saturating_sub(1)
                                            });
                                        breakpoints[i].column =
                                            breakpoint.column.or(breakpoints[i].column);
                                    }
                                }
                                if let Some(message) = &breakpoint.message {
                                    self.set_status(format!("Breakpoint: {}", message));
                                }
                            }
                            "removed" => {
                                let Some(id) = breakpoint.id else {
                                    warn!("DAP breakpoint event missing id");
                                    return false;
                                };
                                for breakpoints in self.breakpoints.values_mut() {
                                    if let Some(i) =
                                        breakpoints.iter().position(|b| b.id == Some(id))
                                    {
                                        breakpoints.remove(i);
                                    }
                                }
                            }
                            reason => {
                                warn!("Unknown breakpoint event: {}", reason);
                            }
                        }
                    }
                    Event::Output(events::OutputBody {
                        category, output, ..
                    }) => {
                        let prefix = match category {
                            Some(category) => {
                                if &category == "telemetry" {
                                    return false;
                                }
                                format!("Debug ({}):", category)
                            }
                            None => "Debug:".to_owned(),
                        };

                        log::info!("{}", output);
                        self.set_status(format!("{} {}", prefix, output));
                    }
                    Event::ProgressStart(body) => {
                        let status = {
                            let debugger = match self.debug_adapters.get_client_mut(id) {
                                Some(debugger) => debugger,
                                None => return false,
                            };

                            debugger.progress_start(body)
                        };

                        self.set_status(status);
                    }
                    Event::ProgressUpdate(body) => {
                        let status = {
                            let debugger = match self.debug_adapters.get_client_mut(id) {
                                Some(debugger) => debugger,
                                None => return false,
                            };

                            debugger.progress_update(body)
                        };

                        if let Some(status) = status {
                            self.set_status(status);
                        }
                    }
                    Event::ProgressEnd(body) => {
                        let status = {
                            let debugger = match self.debug_adapters.get_client_mut(id) {
                                Some(debugger) => debugger,
                                None => return false,
                            };

                            debugger.progress_end(body)
                        };

                        if let Some(status) = status {
                            self.set_status(status);
                        }
                    }
                    Event::Initialized(_) => {
                        self.set_status("Debugger initialized...");
                        let debugger = match self.debug_adapters.get_client_mut(id) {
                            Some(debugger) => debugger,
                            None => return false,
                        };

                        // send existing breakpoints
                        let mut requests = Vec::new();
                        for (path, breakpoints) in &self.breakpoints {
                            match send_breakpoints(debugger, path.clone(), breakpoints) {
                                Ok((sent, reply)) => {
                                    let path = path.clone();
                                    requests.push(async move { (path, sent, reply.await) });
                                }
                                Err(err) => warn!("{err}"),
                            }
                        }
                        // TODO: fetch breakpoints (in case we're attaching)

                        // Events that arrive before the configuration is done need this too.
                        let epoch = debugger.epoch();
                        self.debug_adapters.set_active_client(id);
                        self.on_debugger_reply(
                            epoch,
                            join_all(requests),
                            move |editor, replies| {
                                for (path, sent, reply) in replies {
                                    match reply {
                                        Ok(reply) => {
                                            update_breakpoints(editor, &path, &sent, reply)
                                        }
                                        Err(err) => warn!("Failed to set breakpoints: {err}"),
                                    }
                                }
                                let Some(debugger) = editor.debug_adapters.get_client(id) else {
                                    return;
                                };
                                let reply = debugger.configuration_done();
                                editor.on_debugger_reply(
                                    epoch,
                                    reply,
                                    |editor, reply| match reply {
                                        Ok(()) => editor.set_status("Debugged application started"),
                                        Err(err) => editor.set_error(format!(
                                            "Debugger configuration failed: {err}"
                                        )),
                                    },
                                );
                            },
                        );
                    }
                    Event::Terminated(terminated) => {
                        let debugger = match self.debug_adapters.get_client_mut(id) {
                            Some(debugger) => debugger,
                            None => return false,
                        };

                        let restart_arg = if let Some(terminated) = terminated {
                            terminated.restart
                        } else {
                            None
                        };

                        let restart_bool = restart_arg
                            .as_ref()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let disconnect_args = Some(DisconnectArguments {
                            restart: Some(restart_bool),
                            terminate_debuggee: None,
                            suspend_debuggee: None,
                        });

                        let epoch = debugger.epoch();
                        let connection_type = debugger.connection_type();
                        let reply = debugger.disconnect(disconnect_args);
                        let active = self.debug_adapters.get_active_client().map(Client::id);
                        self.on_debugger_reply(epoch, reply, move |editor, reply| {
                            if let Err(err) = reply {
                                editor.set_error(format!(
                                    "Cannot disconnect debugger upon terminated event receival {err:?}"
                                ));
                                return;
                            }
                            match restart_arg {
                                Some(Value::Bool(false)) | None => {
                                    editor.debugger_terminated(id, active);
                                }
                                Some(arguments) => {
                                    editor.restart_debugging(id, connection_type, arguments);
                                }
                            }
                        });
                    }
                    Event::Exited(resp) => {
                        let exit_code = resp.exit_code;
                        if exit_code != 0 {
                            self.set_error(format!(
                                "Debuggee failed to exit successfully (exit code: {exit_code})."
                            ));
                        }
                    }
                    ev => {
                        log::warn!("Unhandled event {:?}", ev);
                        return false; // return early to skip render
                    }
                }
            }
            Payload::Response(_) => unreachable!(),
            Payload::Request(request) => {
                let reply = match Request::parse(&request.command, request.arguments) {
                    Ok(Request::RunInTerminal(arguments)) => {
                        let config = self.config();
                        let Some(config) = config.terminal.as_ref() else {
                            self.set_error("No external terminal defined");
                            return true;
                        };

                        let process = match std::process::Command::new(&config.command)
                            .args(&config.args)
                            .args(&arguments.args)
                            .spawn()
                        {
                            Ok(process) => process,
                            Err(err) => {
                                self.set_error(format!(
                                    "Error starting external terminal: {}",
                                    err
                                ));
                                return true;
                            }
                        };

                        Ok(json!(dap::requests::RunInTerminalResponse {
                            process_id: Some(process.id()),
                            shell_process_id: None,
                        }))
                    }
                    Ok(Request::StartDebugging(arguments)) => {
                        let debugger = match self.debug_adapters.get_client_mut(id) {
                            Some(debugger) => debugger,
                            None => {
                                self.set_error("No active debugger found.");
                                return true;
                            }
                        };
                        // Currently we only support starting a child debugger if the parent is using the TCP transport
                        let socket = match debugger.socket {
                            Some(socket) => socket,
                            None => {
                                self.set_error("Child debugger can only be started if the parent debugger is using TCP transport.");
                                return true;
                            }
                        };

                        let config = match debugger.config.clone() {
                            Some(config) => config,
                            None => {
                                error!("No configuration found for the debugger.");
                                return true;
                            }
                        };

                        self.start_debugger(Some(socket), config, move |editor, child| {
                            let child = match child {
                                Ok(child) => child,
                                Err(err) => {
                                    editor.set_error(format!(
                                        "Failed to create child debugger: {err:?}"
                                    ));
                                    editor.reply_to_debugger(
                                        id,
                                        request.seq,
                                        &request.command,
                                        Err(err),
                                    );
                                    return;
                                }
                            };
                            let Some(client) = editor.debug_adapters.get_client_mut(child) else {
                                return;
                            };
                            let epoch = client.epoch();
                            let reply = connect(client, arguments.request, arguments.configuration);
                            editor.on_debugger_reply(epoch, reply, move |editor, reply| {
                                if let Err(err) = &reply {
                                    editor.set_error(format!(
                                        "Failed to start debugging session: {err:?}"
                                    ));
                                }
                                let reply = reply.map(|_| json!({ "success": true }));
                                editor.reply_to_debugger(id, request.seq, &request.command, reply);
                            });
                        });
                        return true;
                    }
                    Err(err) => Err(err),
                };

                self.reply_to_debugger(id, request.seq, &request.command, reply);
            }
        }
        true
    }

    fn reply_to_debugger(
        &self,
        id: DebugAdapterId,
        request_seq: u64,
        command: &str,
        reply: dap::Result<Value>,
    ) {
        if let Some(debugger) = self.debug_adapters.get_client(id)
            && let Err(err) = debugger.reply(request_seq, command, reply)
        {
            error!("Failed to reply to the debugger: {err}");
        }
    }

    /// Cleans up after a session. `active` is the client that was active when it ended.
    fn debugger_terminated(&mut self, id: DebugAdapterId, active: Option<DebugAdapterId>) {
        // Another session may have started since.
        if self.debug_adapters.get_active_client().map(Client::id) == active {
            self.debug_adapters.unset_active_client();
        }
        self.debug_adapters.remove_client(id);
        self.set_status("Terminated debugging session and disconnected debugger.");

        // Go through all breakpoints and set verfified to false
        // this should update the UI to show the breakpoints are no longer connected
        for breakpoints in self.breakpoints.values_mut() {
            for breakpoint in breakpoints.iter_mut() {
                breakpoint.verified = false;
            }
        }
    }

    fn restart_debugging(
        &mut self,
        id: DebugAdapterId,
        connection_type: Option<ConnectionType>,
        arguments: Value,
    ) {
        log::info!("Attempting to restart debug session.");
        let Some(connection_type) = connection_type else {
            self.set_error(
                "No starting request found, to be used in restarting the debugging session.",
            );
            return;
        };
        let Some(debugger) = self.debug_adapters.get_client_mut(id) else {
            return;
        };
        let epoch = debugger.epoch();
        let reply = connect(debugger, connection_type, arguments);
        self.on_debugger_reply(epoch, reply, |editor, reply| {
            if let Err(err) = reply {
                editor.set_error(format!("Failed to restart debugging session: {err:?}"));
            }
        });
    }
}

/// Launches or attaches to the program to debug.
pub fn connect(
    debugger: &mut Client,
    connection_type: ConnectionType,
    arguments: Value,
) -> impl Future<Output = dap::Result<Value>> + use<> {
    match connection_type {
        ConnectionType::Launch => debugger.launch(arguments).left_future(),
        ConnectionType::Attach => debugger.attach(arguments).right_future(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_line_has_no_position() {
        let text = nelix_core::Rope::from("one\ntwo\n");
        assert_eq!(dap_pos_to_pos(&text, 0, 0), None);
        assert_eq!(dap_pos_to_pos(&text, 2, 1), Some(4));
        assert_eq!(dap_pos_to_pos(&text, 9, 1), None);
    }

    #[test]
    fn columns_are_utf16_code_units() {
        let text = nelix_core::Rope::from("a😀b\ntwo\n");
        assert_eq!(dap_pos_to_pos(&text, 1, 2), Some(1));
        assert_eq!(dap_pos_to_pos(&text, 1, 4), Some(2));
    }

    #[test]
    fn column_after_the_line_is_its_end() {
        let text = nelix_core::Rope::from("one\r\ntwo\r\n");
        assert_eq!(dap_pos_to_pos(&text, 1, 99), Some(3));
        assert_eq!(dap_pos_to_pos(&text, 2, usize::MAX), Some(8));
    }
}
