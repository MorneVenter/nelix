//! The picker for files that were opened lately.

use std::fs;

use nelix_loader::recent_files::RecentFiles;
use nelix_term::application::Application;
use nelix_view::doc;

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn recent_files_are_remembered_after_a_restart() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let folder = nelix_stdx::path::canonicalize(dir.path());
    let recent_files = RecentFiles::new(folder.join("state"));
    let files = ["one", "two", "gone", "three"].map(|name| folder.join(name));
    for file in &files {
        fs::write(file, "")?;
    }
    let [one, two, gone, three] = &files;

    let mut app = AppBuilder::new().build()?;
    app.editor.recent_files = Some(recent_files.clone());
    let keys = format!(
        ":o {}<ret>:o {}<ret>:o {}<ret>:o {}<ret>",
        one.display(),
        gone.display(),
        two.display(),
        three.display()
    );
    test_key_sequences(&mut app, vec![(Some(&keys), None)], false).await?;
    fs::remove_file(gone)?;

    // The current file isn't offered, so the one before it is first.
    let mut app = AppBuilder::new().with_file(three, None).build()?;
    app.editor.recent_files = Some(recent_files.clone());
    let is_open = |path: &std::path::Path| {
        let path = path.to_owned();
        move |app: &Application| assert_eq!(doc!(app.editor).path(), Some(path.as_path()))
    };
    test_key_sequences(
        &mut app,
        vec![
            (Some("<space>o"), None),
            (None, None),
            (Some("<ret>"), Some(&is_open(two))),
            (Some("<space>o"), None),
            (None, None),
            (Some("<down><ret>"), Some(&is_open(one))),
        ],
        false,
    )
    .await
}
