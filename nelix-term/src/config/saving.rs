//! Saves changes to the config files.

use std::path::Path;

use nelix_loader::{
    config_file::{self, ConfigFile, Error},
    workspace_trust::TrustStatus,
};
use nelix_view::Editor;

/// Changes a config file. A workspace that was trusted stays trusted, because the change was made
/// by the user.
pub fn edit(
    editor: &Editor,
    file: &Path,
    change: impl Fn(&mut ConfigFile) -> Result<(), Error>,
) -> Result<(), Error> {
    let (workspace, _) = nelix_loader::find_workspace();
    let trust = &editor.workspace_trust;
    // What the status was when the file was last read may be out of date.
    trust.forget(&workspace);
    let is_trusted = trust.status(&workspace) == TrustStatus::Trusted;
    config_file::edit(file, change)?;
    if is_trusted && file.starts_with(&workspace) {
        trust.trust(&workspace);
    }
    Ok(())
}
