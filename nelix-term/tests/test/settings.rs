//! The settings menu and the offer to set up a language.

use std::{path::PathBuf, sync::LazyLock};

use tempfile::TempDir;
use tokio::sync::{Mutex, MutexGuard};

use super::*;

/// The files that the menu changes, which all tests of this process share.
struct Files {
    dir: TempDir,
}

static FILES: LazyLock<Mutex<Files>> = LazyLock::new(|| {
    let dir = tempfile::tempdir().unwrap();
    nelix_loader::initialize_config_file(Some(dir.path().join("config.toml")));
    nelix_loader::initialize_lang_config_file(dir.path().join("languages.toml"));
    nelix_loader::tools::initialize_dir(dir.path().join("tools"));
    Mutex::new(Files { dir })
});

/// What a test needs to behave the same after the config was read again.
const BASE: &str = "# mine\n[editor.lsp]\nenable = false # for tests\n";

impl Files {
    /// Waits until no other test uses the files.
    async fn lock() -> MutexGuard<'static, Self> {
        let files = FILES.lock().await;
        std::fs::write(files.config(), BASE).unwrap();
        files
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join("config.toml")
    }

    /// What the menu added to the config.
    fn added(&self) -> String {
        let text = std::fs::read_to_string(self.config()).unwrap();
        assert!(text.contains(BASE), "{text}");
        text.replace(BASE, "").trim().to_owned()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_setting_is_saved_and_used_at_once() -> anyhow::Result<()> {
    let files = Files::lock().await;
    let mut app = AppBuilder::new().build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("<space>,/smart case<ret>"),
                Some(&|app| {
                    assert_status_not_error(&app.editor);
                    assert!(!app.editor.config().search.smart_case);
                    assert_eq!(files.added(), "[editor.search]\nsmart-case = false");
                }),
            ),
            (
                Some("<down>r"),
                Some(&|app| {
                    assert!(app.editor.config().search.smart_case);
                    assert_eq!(files.added(), "");
                }),
            ),
            (Some("<esc><esc>"), None),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_is_shown_before_it_is_saved() -> anyhow::Result<()> {
    let files = Files::lock().await;
    let mut app = AppBuilder::new().build()?;
    let before = app.editor.config().scrolloff;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some(":settings<ret>"),
                Some(&|app| assert_status_not_error(&app.editor)),
            ),
            (
                Some("/scrolloff<ret><up><up>"),
                Some(&|app| {
                    assert_eq!(app.editor.config().scrolloff, before + 2);
                    assert_eq!(files.added(), "");
                }),
            ),
            (
                Some("<esc>"),
                Some(&|app| assert_eq!(app.editor.config().scrolloff, before)),
            ),
            (
                // What isn't a number can't be saved.
                Some("<ret>x<ret>"),
                Some(&|app| {
                    assert_eq!(app.editor.config().scrolloff, before);
                    assert_eq!(files.added(), "");
                }),
            ),
            (
                Some("<backspace><up><ret>"),
                Some(&|app| {
                    assert_eq!(app.editor.config().scrolloff, before + 1);
                    assert_eq!(
                        files.added(),
                        format!("[editor]\nscrolloff = {}", before + 1)
                    );
                }),
            ),
            (Some("<esc><esc>"), None),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_can_be_bound_in_the_menu() -> anyhow::Result<()> {
    let files = Files::lock().await;
    let mut app = AppBuilder::new().with_input_text("#[a|]#b").build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                // The first row binds a `:` command, and the first mode is normal mode.
                Some("<space>,<S-tab><S-tab><ret>echo bound<ret><ret><C-t><ret><esc>"),
                Some(&|app| {
                    assert_status_not_error(&app.editor);
                    assert_eq!(files.added(), "[keys.normal]\nC-t = \":echo bound\"");
                }),
            ),
            (
                Some("<C-t>"),
                Some(&|app| {
                    let (status, _) = app.editor.get_status().unwrap();
                    assert_eq!(status, "bound");
                }),
            ),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_language_can_be_declined_for_good() -> anyhow::Result<()> {
    let files = Files::lock().await;
    let path = files.dir.path().join("file.yaml");
    std::fs::write(&path, "a: 1\n")?;
    let declined = files.dir.path().join("tools").join("declined.toml");

    let mut config = test_config();
    config.editor.lsp.enable = true;
    config.editor.lsp.offer_setup = true;
    let mut app = AppBuilder::new()
        .with_config(config)
        .with_file(&path, None)
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (None, None),
            (
                // Without the question, these keys would change the text.
                Some("<down><down><ret>"),
                Some(&|app| {
                    assert_status_not_error(&app.editor);
                    assert_eq!(std::fs::read_to_string(&declined).unwrap(), "YAML = true\n");
                    assert_eq!(files.added(), "");
                }),
            ),
        ],
        false,
    )
    .await
}
