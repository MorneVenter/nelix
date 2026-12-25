//! Changes single values in `config.toml` and `languages.toml`, and keeps everything else as it
//! was written: comments, order and formatting.

pub mod mistakes;

use std::{
    fmt,
    io::Write,
    path::{Path, PathBuf},
};

use toml::Value;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike};

/// A step on the way to a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A key of a table.
    Key(String),
    /// The entry of an array of tables that has this `name`, as in `[[language]]`.
    Named(String),
}

impl Step {
    pub fn name(&self) -> &str {
        match self {
            Self::Key(name) | Self::Named(name) => name,
        }
    }
}

/// The steps to a dotted path such as `editor.search`.
pub fn keys(path: &str) -> Vec<Step> {
    path.split('.')
        .map(|key| Step::Key(key.to_owned()))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} can't be changed until this mistake in it is fixed: {message}", name(.path))]
    Invalid { path: PathBuf, message: String },
    #[error("{} was changed by another program", name(.0))]
    Changed(PathBuf),
    #[error(
        "{} is read-only. If another program manages it, make the change there",
        name(.0)
    )]
    ReadOnly(PathBuf),
    #[error("`{0}` in the file isn't a table, so nothing can be added to it")]
    NotATable(String),
    #[error("{} couldn't be read or saved: {error}", name(.path))]
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
}

fn name(path: &Path) -> impl fmt::Display + '_ {
    path.file_name().unwrap_or(path.as_os_str()).display()
}

/// Changes a file. The change is made again if another program saves the file in the meantime.
pub fn edit(
    path: &Path,
    change: impl Fn(&mut ConfigFile) -> Result<(), Error>,
) -> Result<(), Error> {
    const TRIES: usize = 3;
    for _ in 1..TRIES {
        let mut file = ConfigFile::read(path)?;
        change(&mut file)?;
        match file.save() {
            Err(Error::Changed(_)) => {}
            result => return result,
        }
    }
    let mut file = ConfigFile::read(path)?;
    change(&mut file)?;
    file.save()
}

/// A config file as it was when it was read. A missing file is an empty one.
#[derive(Debug, Clone)]
pub struct ConfigFile {
    path: PathBuf,
    /// The contents on disk.
    text: String,
    document: DocumentMut,
}

impl ConfigFile {
    pub fn read(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        let text = read_text(&path)?;
        let document = text.parse::<DocumentMut>().map_err(|err| Error::Invalid {
            path: path.clone(),
            message: err.message().to_owned(),
        })?;
        Ok(Self {
            path,
            text,
            document,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn get(&self, steps: &[Step]) -> Option<Value> {
        let mut item = self.document.as_item();
        for step in steps {
            item = match step {
                Step::Key(key) => item.as_table_like()?.get(key)?,
                Step::Named(name) => match item {
                    Item::ArrayOfTables(tables) => {
                        let table = tables.iter().find(|table| is_named(*table, name))?;
                        // There is no `Item` to borrow for an entry, so go on with a copy.
                        let rest = &steps[steps.iter().position(|s| s == step)? + 1..];
                        let entry = Self {
                            path: PathBuf::new(),
                            text: String::new(),
                            document: DocumentMut::from(table.clone()),
                        };
                        return entry.get(rest);
                    }
                    Item::Value(toml_edit::Value::Array(array)) => {
                        let entry = array
                            .iter()
                            .filter_map(|value| value.as_inline_table())
                            .find(|table| is_named(*table, name))?;
                        let rest = &steps[steps.iter().position(|s| s == step)? + 1..];
                        let entry = Self {
                            path: PathBuf::new(),
                            text: String::new(),
                            document: DocumentMut::from(entry.clone().into_table()),
                        };
                        return entry.get(rest);
                    }
                    _ => return None,
                },
            };
        }
        to_value(item)
    }

    /// Sets a value, adding the tables around it if they are missing.
    pub fn set(&mut self, steps: &[Step], value: &Value) -> Result<(), Error> {
        set_in(self.document.as_table_mut(), steps, value)
    }

    /// Removes a value, and the tables around it that are empty then.
    pub fn remove(&mut self, steps: &[Step]) {
        remove_in(self.document.as_table_mut(), steps);
    }

    /// The names of the keys of a table.
    pub fn keys_of(&self, steps: &[Step]) -> Vec<String> {
        match self.get(steps) {
            Some(Value::Table(table)) => table.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// The contents with the changes that were made.
    pub fn contents(&self) -> String {
        let contents = self.document.to_string();
        if self.text.contains("\r\n") {
            contents.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            contents
        }
    }

    /// Whether another program changed the file since it was read.
    pub fn is_outdated(&self) -> bool {
        read_text(&self.path).is_ok_and(|text| text != self.text)
    }

    /// Writes the changes to disk, unless another program changed the file since it was read.
    pub fn save(&mut self) -> Result<(), Error> {
        let contents = self.contents();
        if contents == self.text {
            return Ok(());
        }
        if read_text(&self.path)? != self.text {
            return Err(Error::Changed(self.path.clone()));
        }
        // Keep the file a link if it is one, which is common for shared dotfiles.
        let target = std::fs::canonicalize(&self.path).unwrap_or_else(|_| self.path.clone());
        if nelix_stdx::faccess::readonly(&target) {
            return Err(Error::ReadOnly(self.path.clone()));
        }
        write(&target, contents.as_bytes()).map_err(|error| match error.kind() {
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
                Error::ReadOnly(self.path.clone())
            }
            _ => Error::Io {
                path: self.path.clone(),
                error,
            },
        })?;
        self.text = contents;
        Ok(())
    }
}

fn read_text(path: &Path) -> Result<String, Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(Error::Io {
            path: path.to_owned(),
            error,
        }),
    }
}

/// Replaces a file in one step, so that it is never half written.
fn write(target: &Path, contents: &[u8]) -> std::io::Result<()> {
    let dir = target.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let existing = std::fs::metadata(target).ok();
    let linked = existing.is_some()
        && nelix_stdx::faccess::hardlink_count(target).is_ok_and(|links| links > 1);
    let mut builder = tempfile::Builder::new();
    builder.prefix(".nelix-config");
    let file = match builder.tempfile_in(dir) {
        Ok(file) if !linked => file,
        // Another file can't take its place, but the file itself may still be writable.
        _ if existing.is_some() => return std::fs::write(target, contents),
        Ok(file) => file,
        Err(err) => return Err(err),
    };
    file.as_file().write_all(contents)?;
    file.as_file().sync_all()?;
    match existing {
        Some(_) => nelix_stdx::faccess::copy_metadata(target, file.path())?,
        // Temporary files are private.
        #[cfg(unix)]
        None => {
            use std::os::unix::fs::PermissionsExt;
            let permissions = std::fs::Permissions::from_mode(0o644);
            std::fs::set_permissions(file.path(), permissions)?;
        }
        #[cfg(not(unix))]
        None => {}
    }
    file.persist(target)?;
    Ok(())
}

fn is_named(table: &dyn TableLike, name: &str) -> bool {
    table.get("name").and_then(Item::as_str) == Some(name)
}

fn set_in(table: &mut dyn TableLike, steps: &[Step], value: &Value) -> Result<(), Error> {
    let [Step::Key(key), rest @ ..] = steps else {
        return Ok(());
    };
    match rest {
        [] => {
            let mut new = to_edit(value);
            if let Some(Item::Value(old)) = table.get_mut(key) {
                *new.decor_mut() = old.decor().clone();
                *old = new;
            } else {
                table.remove(key);
                // The space before the bracket of an inline table belongs to its last value.
                if let Some((_, Item::Value(last))) = table.iter_mut().last()
                    && let Some(space) = last.decor().suffix().and_then(|suffix| suffix.as_str())
                    && space.trim().is_empty()
                {
                    new.decor_mut().set_suffix(space.to_owned());
                    last.decor_mut().set_suffix("");
                }
                table.insert(key, Item::Value(new));
            }
            Ok(())
        }
        [Step::Named(name), rest @ ..] => {
            let not_a_table = || Error::NotATable(key.clone());
            if !table.contains_key(key) {
                table.insert(key, Item::ArrayOfTables(ArrayOfTables::new()));
            }
            match table.get_mut(key).ok_or_else(not_a_table)? {
                Item::ArrayOfTables(tables) => {
                    let index = tables.iter().position(|table| is_named(table, name));
                    let index = match index {
                        Some(index) => index,
                        None => {
                            let mut entry = Table::new();
                            entry.insert("name", toml_edit::value(name));
                            tables.push(entry);
                            tables.len() - 1
                        }
                    };
                    let entry = tables.get_mut(index).ok_or_else(not_a_table)?;
                    set_in(entry, rest, value)
                }
                Item::Value(toml_edit::Value::Array(array)) => {
                    let index = array.iter().position(|value| {
                        value
                            .as_inline_table()
                            .is_some_and(|table| is_named(table, name))
                    });
                    let index = index.unwrap_or_else(|| {
                        let mut entry = InlineTable::new();
                        entry.insert("name", name.as_str().into());
                        array.push(entry);
                        array.len() - 1
                    });
                    let entry = array
                        .get_mut(index)
                        .and_then(|value| value.as_inline_table_mut())
                        .ok_or_else(not_a_table)?;
                    set_in(entry, rest, value)
                }
                _ => Err(not_a_table()),
            }
        }
        [Step::Key(_), ..] => {
            if !table.contains_key(key) {
                // A table without a header of its own, until it gets a value.
                let mut new = Table::new();
                new.set_implicit(true);
                table.insert(key, Item::Table(new));
            }
            let next = table
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .ok_or_else(|| Error::NotATable(key.clone()))?;
            set_in(next, rest, value)
        }
    }
}

/// Returns whether nothing is left of the table.
fn remove_in(table: &mut dyn TableLike, steps: &[Step]) -> bool {
    let [Step::Key(key), rest @ ..] = steps else {
        return false;
    };
    let is_empty = match (rest, table.get_mut(key)) {
        (_, None) => return false,
        ([], Some(_)) => true,
        ([Step::Named(name), rest @ ..], Some(Item::ArrayOfTables(tables))) => {
            let Some(index) = tables.iter().position(|table| is_named(table, name)) else {
                return false;
            };
            if let Some(entry) = tables.get_mut(index) {
                remove_in(entry, rest);
                // Only the name is left.
                if entry.len() == 1 && !has_comment(entry) {
                    tables.remove(index);
                }
            }
            tables.is_empty()
        }
        ([Step::Named(name), rest @ ..], Some(Item::Value(toml_edit::Value::Array(array)))) => {
            if let Some(entry) = array
                .iter_mut()
                .filter_map(|value| value.as_inline_table_mut())
                .find(|table| is_named(*table, name))
            {
                remove_in(entry, rest);
            }
            false
        }
        ([Step::Key(_), ..], Some(item)) => {
            let commented = item.as_table().is_some_and(has_comment);
            item.as_table_like_mut()
                .is_some_and(|table| remove_in(table, rest))
                && !commented
        }
        _ => false,
    };
    if is_empty {
        table.remove(key);
    }
    table.is_empty()
}

fn has_comment(table: &Table) -> bool {
    let decor = table.decor();
    [decor.prefix(), decor.suffix()]
        .into_iter()
        .flatten()
        .any(|text| text.as_str().is_none_or(|text| text.contains('#')))
}

fn to_edit(value: &Value) -> toml_edit::Value {
    match value {
        Value::String(value) => value.into(),
        Value::Integer(value) => (*value).into(),
        Value::Float(value) => (*value).into(),
        Value::Boolean(value) => (*value).into(),
        Value::Datetime(value) => (*value).into(),
        Value::Array(values) => values.iter().map(to_edit).collect::<Array>().into(),
        Value::Table(table) => table
            .iter()
            .map(|(key, value)| (key.as_str(), to_edit(value)))
            .collect::<InlineTable>()
            .into(),
    }
}

fn to_value(item: &Item) -> Option<Value> {
    Some(match item {
        Item::None => return None,
        Item::Value(value) => match value {
            toml_edit::Value::String(value) => Value::String(value.value().clone()),
            toml_edit::Value::Integer(value) => Value::Integer(*value.value()),
            toml_edit::Value::Float(value) => Value::Float(*value.value()),
            toml_edit::Value::Boolean(value) => Value::Boolean(*value.value()),
            toml_edit::Value::Datetime(value) => Value::Datetime(*value.value()),
            toml_edit::Value::Array(array) => Value::Array(
                array
                    .iter()
                    .filter_map(|value| to_value(&Item::Value(value.clone())))
                    .collect(),
            ),
            toml_edit::Value::InlineTable(table) => table_to_value(table),
        },
        Item::Table(table) => table_to_value(table),
        Item::ArrayOfTables(tables) => {
            Value::Array(tables.iter().map(|table| table_to_value(table)).collect())
        }
    })
}

fn table_to_value(table: &dyn TableLike) -> Value {
    Value::Table(
        table
            .iter()
            .filter_map(|(key, item)| Some((key.to_owned(), to_value(item)?)))
            .collect(),
    )
}

#[cfg(test)]
mod test {
    use super::*;

    fn file(text: &str) -> ConfigFile {
        ConfigFile {
            path: PathBuf::new(),
            text: text.to_owned(),
            document: text.parse().unwrap(),
        }
    }

    fn value(text: &str) -> Value {
        let table: toml::Table = toml::from_str(&format!("value = {text}")).unwrap();
        table["value"].clone()
    }

    /// Checks what the file looks like after a value is set, and that the value can be read.
    fn check_set(before: &str, path: &str, new: &str, after: &str) {
        let mut file = file(before);
        file.set(&keys(path), &value(new)).unwrap();
        assert_eq!(file.contents(), after);
        assert_eq!(file.get(&keys(path)), Some(value(new)));
    }

    #[test]
    fn a_value_is_replaced_in_place() {
        check_set(
            "# Mine\ntheme = 'nord' # dark\n\n[editor]\n  mouse =   true  # why not\nscrolloff = 1\n",
            "editor.mouse",
            "false",
            "# Mine\ntheme = 'nord' # dark\n\n[editor]\n  mouse =   false  # why not\nscrolloff = 1\n",
        );
        check_set(
            "editor.mouse = true\n",
            "editor.mouse",
            "false",
            "editor.mouse = false\n",
        );
        check_set(
            "[editor]\nsearch = { smart-case = true, wrap-around = true }\n",
            "editor.search.smart-case",
            "false",
            "[editor]\nsearch = { smart-case = false, wrap-around = true }\n",
        );
    }

    #[test]
    fn a_new_value_is_added_to_the_table_it_belongs_to() {
        check_set("", "theme", "'nord'", "theme = \"nord\"\n");
        check_set("", "editor.mouse", "false", "[editor]\nmouse = false\n");
        check_set(
            "",
            "editor.lsp.enable",
            "false",
            "[editor.lsp]\nenable = false\n",
        );
        check_set(
            "[editor]\nmouse = true\n\n# Keys\n[keys.normal]\nq = 'no_op'\n",
            "editor.scrolloff",
            "3",
            "[editor]\nmouse = true\nscrolloff = 3\n\n# Keys\n[keys.normal]\nq = 'no_op'\n",
        );
        check_set(
            "[editor.search]\nsmart-case = true\n",
            "editor.mouse",
            "false",
            "[editor]\nmouse = false\n[editor.search]\nsmart-case = true\n",
        );
        check_set(
            "[editor]\nsearch.smart-case = true\n",
            "editor.search.wrap-around",
            "false",
            "[editor]\nsearch.smart-case = true\nsearch.wrap-around = false\n",
        );
        check_set(
            "[editor]\nsearch = { smart-case = true }\n",
            "editor.search.wrap-around",
            "false",
            "[editor]\nsearch = { smart-case = true, wrap-around = false }\n",
        );
    }

    #[test]
    fn a_value_replaces_a_table() {
        check_set(
            "[editor.auto-pairs]\n'(' = ')'\n\n[editor.lsp]\nenable = false\n",
            "editor.auto-pairs",
            "false",
            "[editor]\nauto-pairs = false\n\n[editor.lsp]\nenable = false\n",
        );
    }

    #[test]
    fn nothing_is_added_below_a_plain_value() {
        let mut file = file("editor = 1\n");
        let result = file.set(&keys("editor.mouse"), &value("true"));
        assert!(matches!(result, Err(Error::NotATable(_))));
    }

    #[test]
    fn windows_line_endings_are_kept() {
        check_set(
            "[editor]\r\nmouse = true\r\n",
            "editor.scrolloff",
            "3",
            "[editor]\r\nmouse = true\r\nscrolloff = 3\r\n",
        );
    }

    #[test]
    fn removing_a_value_removes_empty_tables() {
        let check = |before: &str, path: &str, after: &str| {
            let mut file = file(before);
            file.remove(&keys(path));
            assert_eq!(file.contents(), after, "{path} from {before}");
        };
        let two = "[editor]\nmouse = true\nscrolloff = 1\n";
        check(two, "editor.mouse", "[editor]\nscrolloff = 1\n");
        check("[editor.lsp]\nenable = true\n", "editor.lsp.enable", "");
        check(two, "editor.lsp.enable", two);
        let commented = "# Servers\n[editor.lsp]\nenable = true\n";
        check(commented, "editor.lsp.enable", "# Servers\n[editor.lsp]\n");
    }

    fn language(name: &str, key: &str) -> Vec<Step> {
        let [list, entry, key] = ["language", name, key].map(str::to_owned);
        vec![Step::Key(list), Step::Named(entry), Step::Key(key)]
    }

    #[test]
    fn entries_of_lists_are_found_by_name() {
        for before in [
            "[[language]]\nname = \"rust\"\nauto-format = false # slow\n",
            "language = [{ name = \"rust\", auto-format = false }]\n",
        ] {
            let mut file = file(before);
            let rust = language("rust", "auto-format");
            let lua = language("lua", "auto-format");
            assert_eq!(file.get(&rust), Some(Value::Boolean(false)));
            assert_eq!(file.get(&lua), None);
            file.set(&rust, &Value::Boolean(true)).unwrap();
            assert_eq!(file.contents(), before.replace("false", "true"));
            file.set(&lua, &Value::Boolean(true)).unwrap();
            assert_eq!(file.get(&lua), Some(Value::Boolean(true)));
            assert_eq!(file.get(&rust), Some(Value::Boolean(true)));
        }

        let mut file = file("");
        file.set(&language("lua", "auto-format"), &Value::Boolean(true))
            .unwrap();
        let added = "[[language]]\nname = \"lua\"\nauto-format = true\n";
        assert_eq!(file.contents(), added);
        file.remove(&language("lua", "auto-format"));
        assert_eq!(file.contents(), "");
    }

    #[test]
    fn saving_never_overwrites_what_another_program_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nelix/config.toml");
        let mut file = ConfigFile::read(&path).unwrap();
        file.set(&keys("editor.mouse"), &value("false")).unwrap();
        file.save().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), file.contents());

        std::fs::write(&path, "theme = 'nord'\n").unwrap();
        assert!(file.is_outdated());
        file.set(&keys("editor.mouse"), &value("true")).unwrap();
        assert!(matches!(file.save(), Err(Error::Changed(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "theme = 'nord'\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_stays_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (target, link) = (dir.path().join("dotfile"), dir.path().join("config.toml"));
        std::fs::write(&target, "").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let mut file = ConfigFile::read(&link).unwrap();
        file.set(&keys("theme"), &value("'nord'")).unwrap();
        file.save().unwrap();
        assert!(link.is_symlink());
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            "theme = \"nord\"\n"
        );
    }

    #[test]
    fn a_broken_file_is_not_changed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[editor\n").unwrap();
        assert!(matches!(
            ConfigFile::read(&path),
            Err(Error::Invalid { .. })
        ));
    }
}
