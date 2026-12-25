use nelix_loader::{
    config_file::{
        Step,
        mistakes::{Lenient, Mistake},
    },
    merge_toml_values,
    workspace_trust::WorkspaceTrust,
};
use toml::{Table, Value};

use crate::syntax::{Loader, config::Configuration};

/// Language configuration based on built-in languages.toml.
pub fn default_lang_config() -> Configuration {
    nelix_loader::config::default_lang_config()
        .try_into()
        .expect("Could not deserialize built-in languages.toml")
}

/// Language configuration loader based on built-in languages.toml.
pub fn default_lang_loader() -> Loader {
    Loader::new(default_lang_config()).expect("Could not compile loader for default config")
}

/// Language configuration based on user configured languages.toml. Mistakes in it are left out.
pub fn user_lang_config(trust: &WorkspaceTrust) -> (Configuration, Vec<Mistake>) {
    let mut config = nelix_loader::config::default_lang_config();
    let mut mistakes = Vec::new();
    for file in nelix_loader::config::user_lang_files(trust) {
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                let mut file = Lenient::parse(file, &text);
                config = add_languages(config, &mut file);
                mistakes.append(&mut file.mistakes);
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => mistakes.push(Mistake::unreadable(file, &err)),
        }
    }
    match config.try_into() {
        Ok(config) => (config, mistakes),
        Err(err) => {
            mistakes.push(Mistake::in_languages(err.message().to_owned()));
            (default_lang_config(), mistakes)
        }
    }
}

/// Language configuration loader based on user configured languages.toml. Mistakes in it are left
/// out.
pub fn user_lang_loader(trust: &WorkspaceTrust) -> (Loader, Vec<Mistake>) {
    let (config, mut mistakes) = user_lang_config(trust);
    let loader = Loader::new(config).unwrap_or_else(|err| {
        mistakes.push(Mistake::in_languages(err.to_string()));
        default_lang_loader()
    });
    (loader, mistakes)
}

/// Finds the mistakes in the text of a `languages.toml`.
pub fn mistakes_in_languages(text: &str) -> Vec<Mistake> {
    let mut file = Lenient::parse("languages.toml", text);
    add_languages(nelix_loader::config::default_lang_config(), &mut file);
    file.mistakes
}

/// Adds what is valid in a `languages.toml` to the languages that are known so far.
fn add_languages(config: Value, file: &mut Lenient) -> Value {
    let mut languages = file.keep_valid(|table| {
        let with_defaults =
            merge_toml_values(defaults_for(&config, table), table.clone().into(), 3);
        let result: Result<Configuration, _> = with_defaults.try_into();
        result.map(drop).map_err(|err| err.message().to_owned())
    });
    if let Some(Value::Array(entries)) = languages.get_mut("language") {
        entries.retain(|entry| {
            let name = name_of(entry).unwrap_or_default();
            let missing = ["scope", "file-types"]
                .into_iter()
                .find(|key| entry.get(key).is_none());
            let (Some(key), None) = (missing, language(&config, name)) else {
                return true;
            };
            let steps = vec![Step::Key("language".into()), Step::Named(name.into())];
            file.report(steps, format!("a new language needs `{key}`"));
            false
        });
    }
    merge_toml_values(config, languages.into(), 3)
}

fn name_of(entry: &Value) -> Option<&str> {
    entry.get("name").and_then(Value::as_str)
}

fn language<'a>(config: &'a Value, name: &str) -> Option<&'a Value> {
    let languages = config.get("language")?.as_array()?;
    languages.iter().find(|entry| name_of(entry) == Some(name))
}

/// What is known about the languages in `table`, or placeholders for what a new one needs. Checking
/// against all languages would be slow.
fn defaults_for(config: &Value, table: &Table) -> Value {
    let entries = table.get("language").and_then(Value::as_array);
    let names = entries.into_iter().flatten().filter_map(name_of);
    let languages: Vec<_> = names
        .map(|name| match language(config, name) {
            Some(known) => known.clone(),
            None => toml::toml! { name = name scope = "" file-types = [] }.into(),
        })
        .collect();
    let mut defaults = Table::from_iter([("language".to_owned(), Value::Array(languages))]);
    if let Some(servers) = config.get("language-server") {
        defaults.insert("language-server".to_owned(), servers.clone());
    }
    defaults.into()
}

#[cfg(test)]
mod test {
    use super::*;

    fn read(text: &str) -> (Configuration, Vec<String>) {
        let mut file = Lenient::parse("languages.toml", text);
        let config = add_languages(nelix_loader::config::default_lang_config(), &mut file);
        let mistakes = file.mistakes.iter().map(ToString::to_string).collect();
        (config.try_into().unwrap(), mistakes)
    }

    #[test]
    fn a_mistake_in_a_language_leaves_the_rest_of_it() {
        let (config, mistakes) = read(
            "[[language]]
name = 'rust'
auto-format = 'yes'
text-width = 77

[[language]]
name = 'mine'
scope = 'source.mine'

[language-server.rust-analyzer]
command = 1

[language-server.other]
command = 'other'
",
        );
        let rust = config.language.iter().find(|l| l.language_id == "rust");
        let rust = rust.unwrap();
        assert!(rust.auto_format);
        assert_eq!(rust.text_width, Some(77));
        assert!(config.language.iter().all(|l| l.language_id != "mine"));
        assert_eq!(
            config.language_server["rust-analyzer"].command,
            "rust-analyzer"
        );
        assert_eq!(config.language_server["other"].command, "other");
        assert_eq!(mistakes.len(), 3, "{mistakes:?}");
        for (mistake, start) in mistakes.iter().zip([
            "languages.toml:3: `language.rust.auto-format`: invalid type",
            "languages.toml:11: `language-server.rust-analyzer.command`: invalid type",
            "languages.toml:7: `language.mine`: a new language needs `file-types`",
        ]) {
            assert!(mistake.starts_with(start), "{mistake}");
        }
    }
}
