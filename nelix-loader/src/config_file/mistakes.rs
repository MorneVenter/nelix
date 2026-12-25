//! Reads a config file that has mistakes in it, and leaves out only what is wrong.

use std::{fmt, path::PathBuf};

use serde::Deserialize as _;
use toml::{
    Spanned, Table, Value,
    de::{DeTable, DeValue},
};

use super::Step;

/// Something in a config file that was left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    pub file: PathBuf,
    /// Where it is, counted from 1.
    pub line: Option<usize>,
    /// The way to the value, if the file could be read that far.
    pub steps: Vec<Step>,
    pub message: String,
}

impl Mistake {
    pub fn unreadable(file: PathBuf, error: &std::io::Error) -> Self {
        Self {
            file,
            line: None,
            steps: Vec::new(),
            message: format!("couldn't be read: {error}"),
        }
    }

    /// A mistake in the languages that can't be told apart further.
    pub fn in_languages(message: String) -> Self {
        Self {
            file: crate::lang_config_file(),
            line: None,
            steps: Vec::new(),
            message,
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = self.file.file_name().unwrap_or(self.file.as_os_str());
        write!(f, "{}", file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": ")?;
        if !self.steps.is_empty() {
            let steps: Vec<_> = self.steps.iter().map(Step::name).collect();
            write!(f, "`{}`: ", steps.join("."))?;
        }
        // The rest of a message shows the code around the mistake.
        f.write_str(self.message.lines().next().unwrap_or_default())
    }
}

/// The parts of a file that could be read.
pub struct Lenient<'a> {
    file: PathBuf,
    text: &'a str,
    table: Spanned<DeTable<'a>>,
    pub mistakes: Vec<Mistake>,
}

impl<'a> Lenient<'a> {
    /// Reads TOML and leaves out the lines that aren't valid.
    pub fn parse(file: impl Into<PathBuf>, text: &'a str) -> Self {
        let file = file.into();
        let (mut table, errors) = DeTable::parse_recoverable(text);
        let mistakes: Vec<_> = errors
            .iter()
            .map(|error| Mistake {
                file: file.clone(),
                line: error.span().map(|span| line_at(text, span.start)),
                steps: Vec::new(),
                message: error.message().to_owned(),
            })
            .collect();
        // What the parser guessed on a line with a mistake isn't what the user meant.
        let lines: Vec<_> = mistakes.iter().filter_map(|mistake| mistake.line).collect();
        if !lines.is_empty() {
            drop_lines(table.get_mut(), text, &lines);
        }
        Self {
            file,
            text,
            table,
            mistakes,
        }
    }

    /// The table, without the values that `check` rejects. It is called with tables that hold a
    /// single value.
    pub fn keep_valid(&mut self, check: impl Fn(&Table) -> Result<(), String>) -> Table {
        let table = match Table::deserialize(toml::Deserializer::from(self.table.clone())) {
            Ok(table) => table,
            Err(err) => {
                self.report(Vec::new(), err.message().to_owned());
                return Table::new();
            }
        };
        if check(&table).is_ok() {
            return table;
        }
        let mut rejected = Vec::new();
        let valid = keep_valid(table, &mut Vec::new(), &check, &mut rejected);
        for (steps, message) in rejected {
            self.report(steps, message);
        }
        valid
    }

    /// Adds a mistake in the value that `steps` lead to.
    pub fn report(&mut self, steps: Vec<Step>, message: String) {
        let offset = offset_in_table(self.table.get_ref(), &steps);
        self.mistakes.push(Mistake {
            file: self.file.clone(),
            line: offset.map(|offset| line_at(self.text, offset)),
            steps,
            message,
        });
    }
}

fn offset_in_table(table: &DeTable, steps: &[Step]) -> Option<usize> {
    let (Step::Key(first), rest) = steps.split_first()? else {
        return None;
    };
    let (key, value) = table
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == first)?;
    offset_in_value(value, rest).or(Some(key.span().start))
}

fn offset_in_value(value: &Spanned<DeValue>, steps: &[Step]) -> Option<usize> {
    match (value.get_ref(), steps.split_first()?) {
        (DeValue::Table(table), _) => offset_in_table(table, steps),
        (DeValue::Array(entries), (Step::Named(name), rest)) => {
            let entry = entries.iter().find(|entry| {
                let name_of_entry = entry.get_ref().get("name").map(Spanned::get_ref);
                name_of_entry.and_then(DeValue::as_str) == Some(name)
            })?;
            let line_of_name = || Some(entry.get_ref().get("name")?.span().start);
            offset_in_value(entry, rest).or_else(line_of_name)
        }
        _ => None,
    }
}

fn line_at(text: &str, offset: usize) -> usize {
    let offset = text.floor_char_boundary(offset);
    text[..offset].matches('\n').count() + 1
}

fn drop_lines(table: &mut DeTable, text: &str, lines: &[usize]) {
    let is_wrong = |start: usize, end: usize| {
        let lines_of_value = line_at(text, start)..=line_at(text, end);
        lines.iter().any(|line| lines_of_value.contains(line))
    };
    let wrong: Vec<_> = table
        .iter()
        .filter(|(key, value)| match value.get_ref() {
            // Its values are looked at one by one.
            DeValue::Table(_) => false,
            DeValue::Array(entries) if is_list_of_tables(entries) => false,
            _ => is_wrong(key.span().start, value.span().end.max(key.span().end)),
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in wrong {
        table.remove(&key);
    }
    for (_, value) in table.iter_mut() {
        match value.get_mut() {
            DeValue::Table(table) => drop_lines(table, text, lines),
            DeValue::Array(entries) if is_list_of_tables(entries) => {
                for entry in entries.iter_mut() {
                    if let DeValue::Table(table) = entry.get_mut() {
                        drop_lines(table, text, lines);
                    }
                }
            }
            _ => {}
        }
    }
}

fn is_list_of_tables(entries: &[Spanned<DeValue>]) -> bool {
    !entries.is_empty() && entries.iter().all(|entry| entry.get_ref().is_table())
}

type Check<'a> = &'a dyn Fn(&Table) -> Result<(), String>;

fn keep_valid(
    table: Table,
    path: &mut Vec<Step>,
    check: Check,
    rejected: &mut Vec<(Vec<Step>, String)>,
) -> Table {
    let mut valid = Table::new();
    for (key, value) in table {
        let with_key = |value: Value| Table::from_iter([(key.clone(), value)]);
        let result = check(&with_key(value.clone()));
        path.push(Step::Key(key.clone()));
        match (result, value) {
            (Ok(()), value) => {
                valid.insert(key, value);
            }
            (Err(message), Value::Table(inner)) if !inner.is_empty() => {
                let check = |inner: &Table| check(&with_key(Value::Table(inner.clone())));
                let inner = keep_valid_parts(inner, path, &check, message, rejected);
                if !inner.is_empty() {
                    valid.insert(key, Value::Table(inner));
                }
            }
            (Err(message), Value::Array(entries)) if entries.iter().all(is_named) => {
                let check = |entry: &Table| {
                    check(&with_key(Value::Array(vec![Value::Table(entry.clone())])))
                };
                let entries = keep_valid_entries(entries, path, &check, message, rejected);
                valid.insert(key, Value::Array(entries));
            }
            (Err(message), _) => rejected.push((path.clone(), message)),
        }
        path.pop();
    }
    valid
}

fn is_named(entry: &Value) -> bool {
    entry.get("name").is_some_and(Value::is_str)
}

/// Goes through the values of a table that was rejected as a whole.
fn keep_valid_parts(
    table: Table,
    path: &mut Vec<Step>,
    check: Check,
    message: String,
    rejected: &mut Vec<(Vec<Step>, String)>,
) -> Table {
    let count = rejected.len();
    let valid = keep_valid(table, path, check, rejected);
    if rejected.len() == count {
        // Each value is right, but not all of them together.
        rejected.push((path.clone(), message));
        return Table::new();
    }
    valid
}

fn keep_valid_entries(
    entries: Vec<Value>,
    path: &mut Vec<Step>,
    check: Check,
    message: String,
    rejected: &mut Vec<(Vec<Step>, String)>,
) -> Vec<Value> {
    let mut valid = Vec::new();
    for entry in entries {
        let Value::Table(mut entry) = entry else {
            continue;
        };
        if check(&entry).is_ok() {
            valid.push(Value::Table(entry));
            continue;
        }
        let Some(Value::String(name)) = entry.remove("name") else {
            continue;
        };
        let with_name = |table: &Table| {
            let mut table = table.clone();
            table.insert("name".to_owned(), Value::String(name.clone()));
            table
        };
        path.push(Step::Named(name.clone()));
        let check = |table: &Table| check(&with_name(table));
        let entry = keep_valid_parts(entry, path, &check, message.clone(), rejected);
        path.pop();
        if !entry.is_empty() {
            valid.push(Value::Table(with_name(&entry)));
        }
    }
    valid
}

#[cfg(test)]
mod test {
    use super::*;

    /// Reads a file in which every number must be below 10.
    fn read(text: &str) -> (Table, Vec<String>) {
        fn check(table: &Table) -> Result<(), String> {
            table.values().try_for_each(|value| match value {
                Value::Integer(number) if *number >= 10 => Err(format!("{number} is too high")),
                Value::Table(table) => check(table),
                Value::Array(entries) => entries
                    .iter()
                    .filter_map(Value::as_table)
                    .try_for_each(check),
                _ => Ok(()),
            })
        }
        let mut file = Lenient::parse("dir/config.toml", text);
        let table = file.keep_valid(check);
        let mistakes = file.mistakes.iter().map(ToString::to_string).collect();
        (table, mistakes)
    }

    #[test]
    fn only_the_wrong_values_are_left_out() {
        let (table, mistakes) = read("a = 1\nb = 20\n[c]\nd = 2\n\n[c.e]\nf = 30\ng = 3\n");
        let expected: Table = toml::from_str("a = 1\n[c]\nd = 2\ne.g = 3").unwrap();
        assert_eq!(table, expected);
        assert_eq!(
            mistakes,
            [
                "config.toml:2: `b`: 20 is too high",
                "config.toml:7: `c.e.f`: 30 is too high"
            ]
        );
    }

    #[test]
    fn a_line_that_is_not_toml_is_left_out() {
        let (table, mistakes) = read("a = 1\nb = = 2\nc = 3\n[d]\ne = \"x\nf = 4\n");
        assert_eq!(table.get("a"), Some(&Value::Integer(1)));
        assert_eq!(table.get("b"), None);
        assert_eq!(table.get("c"), Some(&Value::Integer(3)));
        assert_eq!(table["d"].get("e"), None);
        assert_eq!(table["d"].get("f"), Some(&Value::Integer(4)));
        assert!(mistakes[0].starts_with("config.toml:2: "), "{mistakes:?}");
        assert!(mistakes.iter().any(|m| m.starts_with("config.toml:5: ")));
    }

    #[test]
    fn entries_of_lists_are_checked_one_by_one() {
        let text = "[[a]]\nname = 'x'\nb = 1\n[[a]]\nname = 'y'\nb = 2\nc = 30\n";
        let (table, mistakes) = read(text);
        let expected = "a = [{ name = 'x', b = 1 }, { name = 'y', b = 2 }]";
        assert_eq!(table, toml::from_str(expected).unwrap());
        assert_eq!(mistakes, ["config.toml:7: `a.y.c`: 30 is too high"]);
    }

    #[test]
    fn a_file_without_mistakes_is_read_as_it_is() {
        let text = "a = 1\n[b]\nc = ['x']\n";
        assert_eq!(read(text), (toml::from_str(text).unwrap(), Vec::new()));
        assert_eq!(read(""), (Table::new(), Vec::new()));
    }
}
