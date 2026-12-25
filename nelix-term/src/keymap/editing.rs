//! Lists key bindings, finds conflicts between them and changes them in `config.toml`.

use nelix_loader::config_file::{ConfigFile, Error, Step};
use nelix_view::{document::Mode, input::KeyEvent};
use toml::Value;

use super::{KeyTrie, MappableCommand};

/// The commands that some keys run.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub mode: Mode,
    pub keys: Vec<KeyEvent>,
    pub commands: Vec<MappableCommand>,
}

/// What stands in the way of binding some keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conflict {
    /// They run something already.
    Bound(String),
    /// Longer bindings begin with them, and would stop working.
    Prefix(usize),
    /// Their first keys run something, which would stop working.
    Behind { keys: String, command: String },
}

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bound(command) => write!(f, "Replaces {command}"),
            Self::Prefix(1) => write!(f, "Replaces a longer binding that starts with this"),
            Self::Prefix(count) => {
                write!(f, "Replaces {count} longer bindings that start with this")
            }
            Self::Behind { keys, command } => write!(f, "Replaces {command} on {keys}"),
        }
    }
}

pub fn keys_text(keys: &[KeyEvent]) -> String {
    let keys: Vec<_> = keys.iter().map(ToString::to_string).collect();
    keys.join(" ")
}

/// A command as it is written in the config.
pub fn command_text(command: &MappableCommand) -> String {
    match command {
        MappableCommand::Typable { name, args, .. } => format!(":{name} {args}").trim_end().into(),
        MappableCommand::Static { .. } | MappableCommand::Macro { .. } => command.name().into(),
    }
}

impl Binding {
    pub fn text(&self) -> String {
        let commands: Vec<_> = self.commands.iter().map(command_text).collect();
        commands.join(", ")
    }

    pub fn doc(&self) -> String {
        let docs: Vec<_> = self.commands.iter().map(MappableCommand::doc).collect();
        docs.join(", ")
    }

    fn value(&self) -> Value {
        match self.commands.as_slice() {
            [command] => command_text(command).into(),
            commands => Value::Array(commands.iter().map(|c| command_text(c).into()).collect()),
        }
    }
}

fn commands(trie: &KeyTrie) -> Option<&[MappableCommand]> {
    let commands = match trie {
        KeyTrie::MappableCommand(command) => std::slice::from_ref(command),
        KeyTrie::Sequence(commands) => commands,
        KeyTrie::Node(_) => return None,
    };
    let is_unbound = matches!(commands, [command] if command.name() == "no_op");
    (!is_unbound).then_some(commands)
}

/// Every binding of a mode, in the order of the keymap.
pub fn bindings(mode: Mode, trie: &KeyTrie) -> Vec<Binding> {
    fn add(mode: Mode, trie: &KeyTrie, keys: &mut Vec<KeyEvent>, bindings: &mut Vec<Binding>) {
        if let Some(commands) = commands(trie) {
            bindings.push(Binding {
                mode,
                keys: keys.clone(),
                commands: commands.to_vec(),
            });
        }
        for (key, trie) in trie.node().into_iter().flat_map(|node| node.iter()) {
            keys.push(*key);
            add(mode, trie, keys, bindings);
            keys.pop();
        }
    }
    let mut bindings = Vec::new();
    add(mode, trie, &mut Vec::new(), &mut bindings);
    bindings
}

/// Finds what stops working if `keys` are bound to `commands`.
pub fn conflict(
    trie: &KeyTrie,
    keys: &[KeyEvent],
    new_commands: &[MappableCommand],
) -> Option<Conflict> {
    let text = |commands: &[MappableCommand]| {
        let commands: Vec<_> = commands.iter().map(command_text).collect();
        commands.join(", ")
    };
    for length in 1..=keys.len() {
        let (start, rest) = keys.split_at(length);
        let found = trie.search(start)?;
        if let Some(commands) = commands(found) {
            if rest.is_empty() && commands == new_commands {
                return None;
            }
            let command = text(commands);
            return Some(if rest.is_empty() {
                Conflict::Bound(command)
            } else {
                Conflict::Behind {
                    keys: keys_text(start),
                    command,
                }
            });
        }
    }
    // The mode doesn't matter here.
    let longer = bindings(Mode::Normal, trie.search(keys)?).len();
    (longer > 0).then_some(Conflict::Prefix(longer))
}

/// The way to the keys in the file. A key can be written in several ways, so the ones that are in
/// the file already are compared by their meaning.
fn steps(file: &ConfigFile, mode: Mode, keys: &[KeyEvent]) -> Vec<Step> {
    let mut steps = vec![Step::Key("keys".to_owned()), Step::Key(mode.to_string())];
    for key in keys {
        let written = file.keys_of(&steps).into_iter().find(|written| {
            let written: Result<KeyEvent, _> = written.parse();
            written.is_ok_and(|written| written == *key)
        });
        steps.push(Step::Key(written.unwrap_or_else(|| key.to_string())));
    }
    steps
}

/// Whether the file says something about these keys.
pub fn is_in_file(file: &ConfigFile, mode: Mode, keys: &[KeyEvent]) -> bool {
    file.get(&steps(file, mode, keys)).is_some()
}

pub fn bind(file: &mut ConfigFile, binding: &Binding) -> Result<(), Error> {
    let steps = steps(file, binding.mode, &binding.keys);
    // A command on the first keys has to make place for the longer binding.
    for length in 3..steps.len() {
        let is_command = file
            .get(&steps[..length])
            .is_some_and(|value| !value.is_table());
        if is_command {
            file.remove(&steps[..length]);
        }
    }
    file.set(&steps, &binding.value())
}

/// Makes the keys do nothing.
pub fn unbind(file: &mut ConfigFile, mode: Mode, keys: &[KeyEvent]) -> Result<(), Error> {
    let steps = steps(file, mode, keys);
    let defaults = super::default();
    if defaults[&mode].search(keys).is_some() {
        file.set(&steps, &"no_op".into())
    } else {
        file.remove(&steps);
        Ok(())
    }
}

/// Goes back to what the keys do without the file.
pub fn reset(file: &mut ConfigFile, mode: Mode, keys: &[KeyEvent]) {
    let steps = steps(file, mode, keys);
    file.remove(&steps);
}

#[cfg(test)]
mod test {
    use super::*;

    fn keys(text: &str) -> Vec<KeyEvent> {
        let keys = text.split(' ');
        keys.map(|key| key.parse().unwrap()).collect()
    }

    fn binding(text: &str, command: &str) -> Binding {
        Binding {
            mode: Mode::Normal,
            keys: keys(text),
            commands: command.split(',').map(|c| c.parse().unwrap()).collect(),
        }
    }

    fn trie(bindings: &[(&str, &str)]) -> KeyTrie {
        let mut file = file("");
        for (keys, command) in bindings {
            bind(&mut file, &binding(keys, command)).unwrap();
        }
        let table = file.get(&nelix_loader::config_file::keys("keys.normal"));
        table.unwrap().try_into().unwrap()
    }

    fn file(text: &str) -> ConfigFile {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, text).unwrap();
        ConfigFile::read(path).unwrap()
    }

    #[test]
    fn what_stops_working_is_found() {
        let trie = trie(&[
            ("x", "undo"),
            ("g a", "redo"),
            ("g b", ":write now"),
            ("z", "no_op"),
        ]);
        let conflict = |text: &str| {
            conflict(&trie, &keys(text), &["undo".parse().unwrap()]).map(|c| c.to_string())
        };
        assert_eq!(conflict("y"), None);
        assert_eq!(conflict("x"), None);
        assert_eq!(conflict("g c"), None);
        assert_eq!(conflict("z"), None);
        assert_eq!(conflict("z z"), None);
        assert_eq!(conflict("g b").unwrap(), "Replaces :write now");
        assert_eq!(
            conflict("g").unwrap(),
            "Replaces 2 longer bindings that start with this"
        );
        assert_eq!(conflict("x x").unwrap(), "Replaces undo on x");
    }

    #[test]
    fn a_binding_is_written_where_its_keys_are() {
        let check = |before: &str, new: Binding, after: &str| {
            let mut file = file(before);
            bind(&mut file, &new).unwrap();
            assert_eq!(file.contents(), after);
        };
        check(
            "",
            binding("C-s", ":w"),
            "[keys.normal]\nC-s = \":write\"\n",
        );
        check(
            "[keys.normal]\nC-s = \"undo\" # mine\n",
            binding("C-s", "undo,redo"),
            "[keys.normal]\nC-s = [\"undo\", \"redo\"] # mine\n",
        );
        check(
            "[keys.normal]\nspace = { x = \"undo\" }\n",
            binding("space y", "redo"),
            "[keys.normal]\nspace = { x = \"undo\", y = \"redo\" }\n",
        );
        check(
            "[keys.normal]\nx = \"undo\"\n",
            binding("x y", "redo"),
            "[keys.normal.x]\ny = \"redo\"\n",
        );
    }

    #[test]
    fn a_default_binding_needs_an_entry_to_do_nothing() {
        let mut file = file("[keys.normal]\nC-q = \"undo\"\n");
        unbind(&mut file, Mode::Normal, &keys("C-q")).unwrap();
        assert_eq!(file.contents(), "");
        unbind(&mut file, Mode::Normal, &keys("u")).unwrap();
        assert!(is_in_file(&file, Mode::Normal, &keys("u")));
        assert_eq!(file.contents(), "[keys.normal]\nu = \"no_op\"\n");
        reset(&mut file, Mode::Normal, &keys("u"));
        assert_eq!(file.contents(), "");
    }

    #[test]
    fn every_default_binding_can_be_written() {
        let keymap = crate::keymap::default();
        for (mode, trie) in &keymap {
            for binding in bindings(*mode, trie) {
                let mut file = file("");
                bind(&mut file, &binding).unwrap();
                let steps = nelix_loader::config_file::keys(&format!("keys.{mode}"));
                let written: KeyTrie = file.get(&steps).unwrap().try_into().unwrap();
                assert_eq!(bindings(*mode, &written), [binding]);
            }
        }
    }
}
