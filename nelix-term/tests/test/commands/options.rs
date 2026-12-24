//! `:get-option`, `:set-option` and `:toggle-option`.

use super::*;

/// Runs the commands in one editor, checking the status line after each that gives an
/// expected message.
async fn check_status(commands: &[(&str, Option<&str>)]) -> anyhow::Result<()> {
    let checks: Vec<_> = commands
        .iter()
        .map(|&(keys, expected)| {
            move |app: &Application| {
                if let Some(expected) = expected {
                    let (status, _) = app.editor.get_status().expect("a status message");
                    assert_eq!(status, expected, "after {keys}");
                }
            }
        })
        .collect();
    let inputs = commands
        .iter()
        .zip(&checks)
        .map(|((keys, _), check)| (Some(*keys), Some(check as &dyn Fn(&Application))))
        .collect();
    test_key_sequences(&mut AppBuilder::new().build()?, inputs, false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn soft_wrap_options_show_and_accept_their_values() -> anyhow::Result<()> {
    check_status(&[
        (":get soft-wrap.max-wrap<ret>", Some("20")),
        (":set soft-wrap.wrap-indicator +<ret>", None),
        (":get soft-wrap.wrap-indicator<ret>", Some("\"+\"")),
        (
            ":toggle soft-wrap.wrap-at-text-width<ret>",
            Some("'soft-wrap.wrap-at-text-width' is now set to true"),
        ),
    ])
    .await
}
