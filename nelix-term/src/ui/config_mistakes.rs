//! Offers to correct mistakes in the config files, which are left out until then.

use nelix_core::Selection;
use nelix_loader::config_file::{self, mistakes::Mistake};
use nelix_view::{Align, Editor, align_view, editor::ConfigEvent};
use tui::widgets::Row;

use super::{PromptEvent, Select, menu};
use crate::{compositor::Component, config::saving};

const MAX_SHOWN: usize = 8;

enum Choice {
    Open(Mistake),
    Remove(Vec<Mistake>),
    Ignore,
}

impl menu::Item for Choice {
    type Data = ();

    fn format(&self, _data: &Self::Data) -> Row<'_> {
        match self {
            Self::Open(mistake) => format!("Open {}", file_name(mistake)).into(),
            Self::Remove(_) => "Remove these values from the file".into(),
            Self::Ignore => "Continue without them".into(),
        }
    }
}

fn file_name(mistake: &Mistake) -> impl std::fmt::Display + '_ {
    let file = &mistake.file;
    file.file_name().unwrap_or(file.as_os_str()).display()
}

/// Expects at least one mistake.
pub fn prompt(mistakes: Vec<Mistake>) -> Box<dyn Component> {
    let select = Select::new(
        message(&mistakes),
        choices(mistakes),
        (),
        |editor, choice, event| {
            if event == PromptEvent::Validate {
                apply(editor, choice);
            }
        },
    );
    Box::new(select)
}

fn message(mistakes: &[Mistake]) -> String {
    let mut message = String::from("Nelix left these out of your settings:\n");
    for mistake in mistakes.iter().take(MAX_SHOWN) {
        message.push_str(&format!("\n{mistake}"));
    }
    if mistakes.len() > MAX_SHOWN {
        message.push_str(&format!("\nand {} more", mistakes.len() - MAX_SHOWN));
    }
    message
}

fn choices(mistakes: Vec<Mistake>) -> Vec<Choice> {
    let mut choices: Vec<Choice> = Vec::new();
    for mistake in &mistakes {
        let is_listed = choices
            .iter()
            .any(|choice| matches!(choice, Choice::Open(first) if first.file == mistake.file));
        if !is_listed {
            choices.push(Choice::Open(mistake.clone()));
        }
    }
    // What isn't TOML can only be corrected by hand.
    if mistakes.iter().all(|mistake| !mistake.steps.is_empty()) {
        choices.push(Choice::Remove(mistakes));
    }
    choices.push(Choice::Ignore);
    choices
}

fn apply(editor: &mut Editor, choice: &Choice) {
    match choice {
        Choice::Open(mistake) => {
            if let Err(err) = editor.open(&mistake.file, nelix_view::editor::Action::Replace) {
                editor.set_error(err.to_string());
                return;
            }
            let (view, doc) = current!(editor);
            let line = mistake.line.unwrap_or(1) - 1;
            let line = line.min(doc.text().len_lines().saturating_sub(1));
            let position = doc.text().line_to_char(line);
            doc.set_selection(view.id, Selection::point(position));
            align_view(doc, view, Align::Center);
        }
        Choice::Remove(mistakes) => match remove(editor, mistakes) {
            Ok(()) => {
                editor.config_events.0.send(ConfigEvent::Refresh).ok();
            }
            Err(err) => editor.set_error(err.to_string()),
        },
        Choice::Ignore => {}
    }
}

fn remove(editor: &mut Editor, mistakes: &[Mistake]) -> Result<(), config_file::Error> {
    for mistake in mistakes {
        saving::edit(editor, &mistake.file, |file| {
            file.remove(&mistake.steps);
            Ok(())
        })?;
    }
    Ok(())
}
