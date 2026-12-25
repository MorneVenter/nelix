//! Turns the values of settings into form controls and back.

use nelix_view::editor::{
    Config,
    settings::{Kind, Setting},
};
use serde_json::Value;

use super::controls::{Checklist, Control, Dropdown, Entries, Input, Item};

/// The last item of a dropdown for a setting that takes a table too.
const CUSTOM: &str = "Custom…";

/// A value as the menu shows it.
pub fn show(value: &Value) -> String {
    match value {
        Value::Null => "Not set".to_owned(),
        Value::Bool(true) => "On".to_owned(),
        Value::Bool(false) => "Off".to_owned(),
        // Spaces would be invisible.
        Value::String(text) if text.trim().is_empty() => format!("\"{text}\""),
        Value::String(text) => text.clone(),
        Value::Array(values) if values.is_empty() => "None".to_owned(),
        Value::Array(values) => values.iter().map(show).collect::<Vec<_>>().join(", "),
        Value::Number(_) | Value::Object(_) => {
            to_toml(value).map_or_else(String::new, |value| value.to_string())
        }
    }
}

/// A value for a config file. There is none for `null`, which has to be left out.
pub fn to_toml(value: &Value) -> Option<toml::Value> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(value) => (*value).into(),
        Value::Number(number) => match number.as_i64() {
            Some(number) => number.into(),
            None => number.as_f64()?.into(),
        },
        Value::String(text) => text.clone().into(),
        Value::Array(values) => toml::Value::Array(values.iter().filter_map(to_toml).collect()),
        Value::Object(values) => {
            let values = values.iter();
            let values = values.filter_map(|(key, value)| Some((key.clone(), to_toml(value)?)));
            toml::Value::Table(values.collect())
        }
    })
}

/// The control for a setting, or `None` if it is only on or off.
pub fn control(kind: &Kind, value: &Value) -> Option<Control> {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => to_toml(value).map_or_else(String::new, |value| value.to_string()),
    };
    Some(match kind {
        Kind::Bool => return None,
        Kind::Integer { .. } => Control::Input(Input::number(text)),
        Kind::Char | Kind::Text | Kind::Table(_) => Control::Input(Input::new(text)),
        Kind::Optional(kind) => return control(kind, value),
        Kind::Choice(_) => {
            let items = items(kind);
            let current = items.iter().position(|item| item.label == text);
            Control::Dropdown(Dropdown::new(items, current))
        }
        Kind::OrTable(simple, _) => {
            let mut items = items(simple);
            items.push(Item::new(CUSTOM, "Write a table of values"));
            let current = match value {
                Value::Object(_) => Some(items.len() - 1),
                value => items.iter().position(|item| item.label == show(value)),
            };
            Control::Dropdown(Dropdown::new(items, current))
        }
        Kind::List(kind @ Kind::Choice(_)) => {
            let items = items(kind);
            let values = value.as_array().into_iter().flatten();
            let chosen = values.filter_map(|value| {
                let value = value.as_str()?;
                items.iter().position(|item| item.label == value)
            });
            let chosen: Vec<_> = chosen.collect();
            Control::Checklist(Checklist::new(items, &chosen))
        }
        Kind::List(_) => {
            let values = value.as_array().into_iter().flatten();
            let entries = values.map(|value| match value {
                Value::String(text) => text.clone(),
                value => value.to_string(),
            });
            Control::Entries(Entries::new(entries.collect()))
        }
    })
}

fn items(kind: &Kind) -> Vec<Item> {
    match kind {
        Kind::Bool => vec![Item::new("On", ""), Item::new("Off", "")],
        Kind::Choice(choices) => choices
            .iter()
            .filter(|choice| choice.available)
            .map(|choice| Item::new(choice.value, choice.help))
            .collect(),
        _ => Vec::new(),
    }
}

/// The control to write a table with, if that was chosen in a dropdown.
pub fn custom_control(setting: &Setting, control: &Control, value: &Value) -> Option<Control> {
    let (Kind::OrTable(_, example), Control::Dropdown(dropdown)) = (&setting.kind, control) else {
        return None;
    };
    if dropdown.selected_label() != Some(CUSTOM) {
        return None;
    }
    let text = match value {
        Value::Object(_) => show(value),
        _ => (*example).to_owned(),
    };
    Some(Control::Input(Input::new(text)))
}

/// What is chosen or typed, if the setting accepts it. `Ok(None)` means that it isn't a value yet.
pub fn read(
    setting: &Setting,
    control: &Control,
    config: &Config,
) -> Result<Option<Value>, String> {
    let Some(value) = read_kind(&setting.kind, control)? else {
        return Ok(None);
    };
    config
        .with_setting(setting.name, value.clone())
        .map_err(|err| err.to_string())?;
    Ok(Some(value))
}

fn read_kind(kind: &Kind, control: &Control) -> Result<Option<Value>, String> {
    Ok(Some(match control {
        Control::Dropdown(dropdown) => match (dropdown.selected_label(), kind) {
            (None | Some(CUSTOM), _) => return Ok(None),
            (Some(label), Kind::OrTable(Kind::Bool, _)) => Value::Bool(label == "On"),
            (Some(label), _) => label.into(),
        },
        Control::Input(input) => match kind {
            Kind::Optional(_) if input.text().trim().is_empty() => Value::Null,
            kind => read_text(kind, input.text())?,
        },
        Control::Checklist(checklist) => checklist.chosen().into(),
        Control::Entries(entries) => {
            let Kind::List(kind) = kind else {
                return Ok(None);
            };
            let values = entries.entries().iter().map(|text| read_text(kind, text));
            Value::Array(values.collect::<Result<_, _>>()?)
        }
        Control::Capture(_) => return Ok(None),
    }))
}

fn read_text(kind: &Kind, text: &str) -> Result<Value, String> {
    match kind {
        Kind::Optional(kind) => read_text(kind, text),
        Kind::Integer { min, max } => {
            let number = text.trim().parse::<i64>().ok().filter(|number| {
                min.is_none_or(|min| *number >= min)
                    && max.is_none_or(|max| u64::try_from(*number).map_or(true, |n| n <= max))
            });
            number.map(Value::from).ok_or_else(|| match (min, max) {
                (Some(min), Some(max)) => format!("Needs a whole number from {min} to {max}"),
                (Some(min), None) => format!("Needs a whole number of at least {min}"),
                (None, _) => "Needs a whole number".to_owned(),
            })
        }
        Kind::Char if text.chars().count() != 1 => Err("Needs a single character".to_owned()),
        Kind::Table(_) | Kind::OrTable(..) => {
            let table: toml::Table = toml::from_str(&format!("value = {text}"))
                .map_err(|err| err.message().to_owned())?;
            let value = table.get("value").filter(|value| value.is_table());
            let value = value.ok_or("Needs a table, such as { key = \"value\" }")?;
            serde_json::to_value(value).map_err(|err| err.to_string())
        }
        _ => Ok(text.into()),
    }
}

/// Checks what was typed after a change, and shows what is wrong with it.
pub fn check(setting: &Setting, control: &mut Control, config: &Config) -> Option<Value> {
    let result = read(setting, control, config);
    let (value, error) = match result {
        Ok(value) => (value, None),
        Err(error) => (None, Some(error)),
    };
    match control {
        Control::Input(input) => input.error = error,
        Control::Entries(entries) => entries.error = error,
        Control::Dropdown(_) | Control::Checklist(_) | Control::Capture(_) => {}
    }
    value
}

#[cfg(test)]
mod test {
    use nelix_view::editor::settings::SETTINGS;

    use super::*;

    fn type_text(control: &mut Control, text: &str) {
        control.paste(text);
    }

    /// If this fails for a new setting, its kind has no control that can hold its default.
    #[test]
    fn every_setting_can_be_changed_in_the_menu() {
        let config = Config::default();
        for setting in SETTINGS {
            let value = config.setting(setting.name).unwrap();
            let Some(control) = control(&setting.kind, &value) else {
                assert!(value.is_boolean(), "{}", setting.name);
                continue;
            };
            let control = custom_control(setting, &control, &value).unwrap_or(control);
            let read = read(setting, &control, &config).unwrap();
            assert_eq!(read, Some(value), "{}", setting.name);
        }
    }

    #[test]
    fn text_is_checked_while_it_is_typed() {
        let config = Config::default();
        let error = |name: &str, text: &str| {
            let setting = Setting::find(name).unwrap();
            let mut control = control(&setting.kind, &Value::Null).unwrap();
            type_text(&mut control, text);
            let value = check(setting, &mut control, &config);
            let Control::Input(input) = control else {
                panic!("{name} is not an input");
            };
            assert_eq!(value.is_none(), input.error.is_some());
            input.error
        };
        assert_eq!(error("completion-trigger-len", "3"), None);
        assert_eq!(
            error("completion-trigger-len", "300").unwrap(),
            "Needs a whole number from 0 to 255"
        );
        assert_eq!(
            error("text-width", "").unwrap(),
            "Needs a whole number of at least 0"
        );
        assert_eq!(
            error("default-yank-register", "ab").unwrap(),
            "Needs a single character"
        );
        assert_eq!(error("terminal", ""), None);
        assert!(error("terminal", "{ command = 1 }").is_some());
        assert_eq!(error("terminal", "{ command = \"tmux\", args = [] }"), None);
    }

    #[test]
    fn a_table_is_written_as_text() {
        let config = Config::default();
        let setting = Setting::find("auto-pairs").unwrap();
        let on = Value::Bool(true);
        let mut dropdown = control(&setting.kind, &on).unwrap();
        assert_eq!(read(setting, &dropdown, &config), Ok(Some(on.clone())));
        assert!(custom_control(setting, &dropdown, &on).is_none());
        type_text(&mut dropdown, "Custom");
        assert_eq!(read(setting, &dropdown, &config), Ok(None));
        let input = custom_control(setting, &dropdown, &on).unwrap();
        let value = read(setting, &input, &config).unwrap().unwrap();
        assert_eq!(value, serde_json::json!({ "(": ")", "{": "}" }));
    }

    #[test]
    fn values_are_shown_in_plain_words() {
        let show = |value| show(&value);
        assert_eq!(show(serde_json::json!(null)), "Not set");
        assert_eq!(show(serde_json::json!(true)), "On");
        assert_eq!(show(serde_json::json!(" ")), "\" \"");
        assert_eq!(show(serde_json::json!([1, 2])), "1, 2");
        assert_eq!(show(serde_json::json!({ "a": "b" })), "{ a = \"b\" }");
    }
}
