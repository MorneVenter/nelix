//! Starting the debugger and evaluating expressions in it.

use super::*;

pub(super) fn debug_eval(
    cx: &mut compositor::Context,
    args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    if let Some(debugger) = cx.editor.debug_adapters.get_active_client() {
        let (frame, thread_id) = match (debugger.active_frame, debugger.thread_id) {
            (Some(frame), Some(thread_id)) => (frame, thread_id),
            _ => {
                bail!("Cannot find current stack frame to access variables")
            }
        };

        let Some(frame_id) = debugger
            .stack_frames
            .get(&thread_id)
            .and_then(|frames| frames.get(frame))
            .map(|frame| frame.id)
        else {
            bail!("No stack frame {frame} for thread {thread_id}");
        };
        let epoch = debugger.thread_epoch(thread_id);
        let reply = debugger.eval(args.join(" "), Some(frame_id));
        cx.editor
            .on_debugger_reply(epoch, reply, |editor, reply| match reply {
                Ok(response) => editor.set_status(response.result),
                Err(err) => editor.set_error(format!("'debug-eval': {err}")),
            });
    }
    Ok(())
}

pub(super) fn debug_start(
    cx: &mut compositor::Context,
    args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let mut args: Vec<_> = args.into_iter().collect();
    let name = match args.len() {
        0 => None,
        _ => Some(args.remove(0)),
    };
    dap_start_impl(cx, name.as_deref(), None, Some(args))
}

pub(super) fn debug_remote(
    cx: &mut compositor::Context,
    args: Args,
    event: PromptEvent,
) -> anyhow::Result<()> {
    if event != PromptEvent::Validate {
        return Ok(());
    }

    let mut args: Vec<_> = args.into_iter().collect();
    let address = match args.len() {
        0 => None,
        _ => Some(args.remove(0).parse()?),
    };
    let name = match args.len() {
        0 => None,
        _ => Some(args.remove(0)),
    };
    dap_start_impl(cx, name.as_deref(), address, Some(args))
}
