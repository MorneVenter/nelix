use super::{language_server::SlowServer, *};

/// Moving a file asks language servers for edits first. The editor has to stay usable meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn moving_a_file_does_not_wait_for_a_language_server() -> anyhow::Result<()> {
    let mut server = SlowServer::start("", "result").await?;
    let from = server.path.clone();
    let to = from.with_file_name("to.fake");

    let keys = format!(":move {}<ret>ityped<esc>", to.display());
    server.press(&keys).await?;
    assert_eq!(server.text().trim_end(), "typed");
    assert!(from.exists(), "the server hasn't replied yet");

    server.release()?;
    server.wait_until(|_| !from.exists()).await;
    test_key_sequence(&mut server.app, Some(":wq<ret>"), None, true).await?;
    assert_eq!(std::fs::read_to_string(to)?.trim_end(), "from server typed");
    Ok(())
}
