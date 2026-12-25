//! Copying to, pasting from and replacing with registers and the clipboard.

use super::*;
use crate::job::Finish;

// Yank / Paste

pub(super) fn yank(cx: &mut Context) {
    yank_impl(
        cx.editor,
        cx.register
            .unwrap_or(cx.editor.config().default_yank_register),
    );
    exit_select_mode(cx);
}

pub(super) fn yank_to_clipboard(cx: &mut Context) {
    yank_impl(cx.editor, '+');
    exit_select_mode(cx);
}

pub(super) fn yank_to_primary_clipboard(cx: &mut Context) {
    yank_impl(cx.editor, '*');
    exit_select_mode(cx);
}

pub(super) fn yank_impl(editor: &mut Editor, register: char) {
    let (view, doc) = current!(editor);
    let text = doc.text().slice(..);

    let values: Vec<String> = doc
        .selection(view.id)
        .fragments(text)
        .map(Cow::into_owned)
        .collect();
    let selections = values.len();

    match editor.registers.write(register, values) {
        Ok(_) => editor.set_status(format!(
            "yanked {selections} selection{} to register {register}",
            if selections == 1 { "" } else { "s" }
        )),
        Err(err) => editor.set_error(err.to_string()),
    }
}

pub(super) fn yank_joined_impl(editor: &mut Editor, separator: &str, register: char) {
    let (view, doc) = current!(editor);
    let text = doc.text().slice(..);

    let selection = doc.selection(view.id);
    let selections = selection.len();
    let joined = selection
        .fragments(text)
        .fold(String::new(), |mut acc, fragment| {
            if !acc.is_empty() {
                acc.push_str(separator);
            }
            acc.push_str(&fragment);
            acc
        });

    match editor.registers.write(register, vec![joined]) {
        Ok(_) => editor.set_status(format!(
            "joined and yanked {selections} selection{} to register {register}",
            if selections == 1 { "" } else { "s" }
        )),
        Err(err) => editor.set_error(err.to_string()),
    }
}

pub(super) fn yank_joined(cx: &mut Context) {
    let separator = doc!(cx.editor).line_ending.as_str();
    yank_joined_impl(
        cx.editor,
        separator,
        cx.register
            .unwrap_or(cx.editor.config().default_yank_register),
    );
    exit_select_mode(cx);
}

pub(super) fn yank_joined_to_clipboard(cx: &mut Context) {
    let line_ending = doc!(cx.editor).line_ending;
    yank_joined_impl(cx.editor, line_ending.as_str(), '+');
    exit_select_mode(cx);
}

pub(super) fn yank_joined_to_primary_clipboard(cx: &mut Context) {
    let line_ending = doc!(cx.editor).line_ending;
    yank_joined_impl(cx.editor, line_ending.as_str(), '*');
    exit_select_mode(cx);
}

pub(crate) fn yank_main_selection_to_register(editor: &mut Editor, register: char) {
    let (view, doc) = current!(editor);
    let text = doc.text().slice(..);

    let selection = doc.selection(view.id).primary().fragment(text).to_string();

    match editor.registers.write(register, vec![selection]) {
        Ok(_) => editor.set_status(format!("yanked primary selection to register {register}",)),
        Err(err) => editor.set_error(err.to_string()),
    }
}

pub(super) fn yank_main_selection_to_clipboard(cx: &mut Context) {
    yank_main_selection_to_register(cx.editor, '+');
    exit_select_mode(cx);
}

pub(super) fn yank_main_selection_to_primary_clipboard(cx: &mut Context) {
    yank_main_selection_to_register(cx.editor, '*');
    exit_select_mode(cx);
}

#[derive(Copy, Clone)]
pub(crate) enum Paste {
    Before,
    After,
    Cursor,
}

pub(super) static LINE_ENDING_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\r\n|\r|\n").unwrap());

pub(super) fn paste_impl(
    values: &[String],
    doc: &mut Document,
    view: &mut View,
    action: Paste,
    count: usize,
    mode: Mode,
) {
    if values.is_empty() {
        return;
    }

    if mode == Mode::Insert {
        doc.append_changes_to_history(view);
    }

    // if any of values ends with a line ending, it's linewise paste
    let linewise = values
        .iter()
        .any(|value| get_line_ending_of_str(value).is_some());

    let map_value = |value| {
        let value = LINE_ENDING_REGEX.replace_all(value, doc.line_ending.as_str());
        let mut out = Tendril::from(value.as_ref());
        for _ in 1..count {
            out.push_str(&value);
        }
        out
    };

    let repeat = std::iter::repeat(
        // `values` is asserted to have at least one entry above.
        map_value(values.last().unwrap()),
    );

    let mut values = values.iter().map(|value| map_value(value)).chain(repeat);

    let text = doc.text();
    let selection = doc.selection(view.id);

    let mut offset = 0;
    let mut ranges = SmallVec::with_capacity(selection.len());
    // Lines pasted after a last line without a line ending have to start on a new line.
    let mut in_unfinished_line = text.len_chars() > 0 && get_line_ending(&text.slice(..)).is_none();

    let mut transaction = Transaction::change_by_selection(text, selection, |range| {
        let pos = match (action, linewise) {
            // paste linewise before
            (Paste::Before, true) => text.line_to_char(text.char_to_line(range.from())),
            // paste linewise after
            (Paste::After, true) => {
                let line = range.line_range(text.slice(..)).1;
                text.line_to_char((line + 1).min(text.len_lines()))
            }
            // paste insert
            (Paste::Before, false) => range.from(),
            // paste append
            (Paste::After, false) => range.to(),
            // paste at cursor
            (Paste::Cursor, _) => range.cursor(text.slice(..)),
        };

        let mut value = values.next();

        let value_len = value
            .as_ref()
            .map(|content| content.chars().count())
            .unwrap_or_default();
        if let (Paste::After, true, Some(value)) = (action, linewise, &mut value)
            && pos == text.len_chars()
        {
            let ends_line = get_line_ending_of_str(value).is_some();
            if in_unfinished_line {
                value.insert_str(0, doc.line_ending.as_str());
                // The added line ending stays out of the new selection.
                offset += doc.line_ending.len_chars();
            }
            in_unfinished_line = !ends_line;
        }
        let anchor = offset + pos;

        let new_range = Range::new(anchor, anchor + value_len).with_direction(range.direction());
        ranges.push(new_range);
        offset += value_len;

        (pos, pos, value)
    });

    if mode == Mode::Normal {
        transaction = transaction.with_selection(Selection::new(ranges, selection.primary_index()));
    }

    doc.apply(&transaction, view.id);
    doc.append_changes_to_history(view);
}

pub(crate) fn paste_bracketed_value(cx: &mut Context, contents: String) {
    let count = cx.count();
    let paste = match cx.editor.mode {
        Mode::Insert | Mode::Select => Paste::Cursor,
        Mode::Normal => Paste::Before,
    };
    let (view, doc) = current!(cx.editor);
    paste_impl(&[contents], doc, view, paste, count, cx.editor.mode);
    exit_select_mode(cx);
}

pub(super) fn paste_clipboard_after(cx: &mut Context) {
    paste(cx.editor, cx.jobs, '+', Paste::After, cx.count());
    exit_select_mode(cx);
}

pub(super) fn paste_clipboard_before(cx: &mut Context) {
    paste(cx.editor, cx.jobs, '+', Paste::Before, cx.count());
    exit_select_mode(cx);
}

pub(super) fn paste_primary_clipboard_after(cx: &mut Context) {
    paste(cx.editor, cx.jobs, '*', Paste::After, cx.count());
    exit_select_mode(cx);
}

pub(super) fn paste_primary_clipboard_before(cx: &mut Context) {
    paste(cx.editor, cx.jobs, '*', Paste::Before, cx.count());
    exit_select_mode(cx);
}

pub(super) fn replace_with_yanked(cx: &mut Context) {
    replace_selections_with_register(
        cx.editor,
        cx.jobs,
        cx.register
            .unwrap_or(cx.editor.config().default_yank_register),
        cx.count(),
    );
    exit_select_mode(cx);
}

/// Reads `register` and passes its values to `apply`. If that takes a program, this returns first,
/// and later input is held back until the program is done.
fn with_register(
    editor: &mut Editor,
    jobs: &mut Jobs,
    register: char,
    apply: impl FnOnce(&mut Editor, Vec<String>) + Send + 'static,
) {
    let Some(contents) = editor.registers.fetch_clipboard(register) else {
        let values = editor.registers.read(register, editor);
        let values = values.map(|values| values.map(Cow::into_owned).collect());
        apply(editor, values.unwrap_or_default());
        return;
    };
    let target = focus(editor);
    jobs.foreground
        .start("read the clipboard".to_owned(), move |_| async move {
            let contents = contents.await;
            let finish: Finish = Box::new(move |compositor, cx| {
                // A completion that was requested earlier may have opened. It relies on the text
                // staying as it is.
                if let Some(view) = compositor.find::<ui::EditorView>() {
                    view.clear_completion(cx.editor);
                }
                // A language server can show another document meanwhile.
                if focus(cx.editor) != target {
                    cx.editor
                        .set_error("Not pasted, because another buffer was opened meanwhile");
                    return;
                }
                let values = cx.editor.registers.clipboard_values(register, contents);
                let values = values.map(Cow::into_owned).collect();
                apply(cx.editor, values);
                ui::EditorView::finish_edit(cx.editor);
            });
            Ok(finish)
        });
}

pub(crate) fn replace_selections_with_register(
    editor: &mut Editor,
    jobs: &mut Jobs,
    register: char,
    count: usize,
) {
    with_register(editor, jobs, register, move |editor, values| {
        replace_selections(editor, &values, count)
    });
}

fn replace_selections(editor: &mut Editor, values: &[String], count: usize) {
    let Some(last) = values.last() else {
        return;
    };
    let scrolloff = editor.config().scrolloff;
    let (view, doc) = current_ref!(editor);

    let map_value = |value: &str| {
        let value = LINE_ENDING_REGEX.replace_all(value, doc.line_ending.as_str());
        let mut out = Tendril::from(value.as_ref());
        for _ in 1..count {
            out.push_str(&value);
        }
        out
    };
    let repeat = std::iter::repeat(map_value(last));
    let mut values = values.iter().map(|value| map_value(value)).chain(repeat);
    let selection = doc.selection(view.id);
    let transaction = Transaction::change_by_selection(doc.text(), selection, |range| {
        if !range.is_empty() {
            (range.from(), range.to(), Some(values.next().unwrap()))
        } else {
            (range.from(), range.to(), None)
        }
    });
    drop(values);

    let (view, doc) = current!(editor);
    doc.apply(&transaction, view.id);
    doc.append_changes_to_history(view);
    view.ensure_cursor_in_view(doc, scrolloff);
}

pub(super) fn replace_selections_with_clipboard(cx: &mut Context) {
    replace_selections_with_register(cx.editor, cx.jobs, '+', cx.count());
    exit_select_mode(cx);
}

pub(super) fn replace_selections_with_primary_clipboard(cx: &mut Context) {
    replace_selections_with_register(cx.editor, cx.jobs, '*', cx.count());
    exit_select_mode(cx);
}

pub(crate) fn paste(
    editor: &mut Editor,
    jobs: &mut Jobs,
    register: char,
    pos: Paste,
    count: usize,
) {
    // The caller can leave select mode before the values are there.
    let mode = editor.mode;
    with_register(editor, jobs, register, move |editor, values| {
        let (view, doc) = current!(editor);
        paste_impl(&values, doc, view, pos, count, mode);
    });
}

pub(super) fn paste_after(cx: &mut Context) {
    paste(
        cx.editor,
        cx.jobs,
        cx.register
            .unwrap_or(cx.editor.config().default_yank_register),
        Paste::After,
        cx.count(),
    );
    exit_select_mode(cx);
}

pub(super) fn paste_before(cx: &mut Context) {
    paste(
        cx.editor,
        cx.jobs,
        cx.register
            .unwrap_or(cx.editor.config().default_yank_register),
        Paste::Before,
        cx.count(),
    );
    exit_select_mode(cx);
}
