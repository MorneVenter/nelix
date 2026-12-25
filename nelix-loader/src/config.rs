use std::{path::PathBuf, str::from_utf8};

use crate::workspace_trust::{TrustQuery, WorkspaceTrust};

/// Default built-in languages.toml.
pub fn default_lang_config() -> toml::Value {
    let default_config = include_bytes!("../../languages.toml");
    toml::from_str(from_utf8(default_config).unwrap())
        .expect("Could not parse built-in languages.toml to valid toml")
}

/// The files that change the default languages, from the least to the most important.
pub fn user_lang_files(trust: &WorkspaceTrust) -> Vec<PathBuf> {
    let mut files = vec![crate::lang_config_file()];
    if trust.query_current(TrustQuery::LocalConfig).is_trusted() {
        files.push(crate::workspace_lang_config_file());
    }
    files
}

/// User configured languages.toml file, merged with the default config.
///
/// Workspace-local `.nelix/languages.toml` is merged in only when the current
/// workspace is trusted for [`TrustQuery::LocalConfig`].
pub fn user_lang_config(trust: &WorkspaceTrust) -> Result<toml::Value, toml::de::Error> {
    let config = user_lang_files(trust)
        .iter()
        .filter_map(|file| {
            std::fs::read_to_string(file)
                .map(|config| toml::from_str(&config))
                .ok()
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .fold(default_lang_config(), |a, b| {
            crate::merge_toml_values(a, b, 3)
        });

    Ok(config)
}
