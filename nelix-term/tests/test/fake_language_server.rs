//! A language server for the integration tests, which doesn't reply until it is told to.
//!
//! Usage: `fake-language-server <release file> <reply>`. Requests that commands wait for are
//! answered once the release file exists, in the way that `<reply>` says:
//!
//! - `result`: with an edit
//! - `error`: with an error
//! - `outdated-once`: like a server that gives up the first time because the text changed
//! - `then-completions`: with an edit, and completions after the first come a little later
//! - `exit`: not at all, because the server exits
//! - `diagnostics`: with an edit, and each opened file gets a diagnostic
//! - `prefixed`: with an edit, and the completion is `$some-name`
//! - `slow-start`: with an edit, and the server isn't initialized before the release file exists
//! - `watch`: with an edit, and the server asks for changes to `*.watched` files around the first
//!   opened file. It adds a line to `<release file>.changed` for each: the kind of change and URI
//!
//! It adds a line to `<release file>.opened` for each file that is opened: its process, version and
//! URI.

use std::{
    fs::File,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process, thread,
    time::Duration,
};

use serde_json::{Value, json};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let release = PathBuf::from(args.next().expect("the path of the release file"));
    let mut reply = args.next().expect("the kind of reply");

    let mut completions = 0;
    let mut watching = false;
    let mut stdin = io::stdin().lock();
    while let Some(message) = read(&mut stdin)? {
        let (Some(method), id) = (message["method"].as_str(), &message["id"]) else {
            continue;
        };
        if method == "exit" {
            break;
        }
        if method == "textDocument/didOpen" {
            let document = &message["params"]["textDocument"];
            let uri = document["uri"].as_str().unwrap_or_default();
            let line = format!("{} {} {uri}\n", process::id(), document["version"]);
            let log = release.with_extension("opened");
            let mut log = File::options().create(true).append(true).open(log)?;
            log.write_all(line.as_bytes())?;
            if reply == "diagnostics" {
                let start = json!({ "line": 0, "character": 0 });
                let range = json!({ "start": start, "end": start });
                let diagnostics = json!([{ "range": range, "message": "wrong" }]);
                send(json!({
                    "method": "textDocument/publishDiagnostics",
                    "params": { "uri": uri, "diagnostics": diagnostics },
                }))?;
            }
        }
        if method == "textDocument/didOpen" && reply == "watch" && !watching {
            watching = true;
            let uri = message["params"]["textDocument"]["uri"].as_str();
            let folder = uri.and_then(|uri| uri.rsplit_once('/')).unwrap_or_default();
            let pattern = json!({ "baseUri": folder.0, "pattern": "**/*.watched" });
            let options = json!({ "watchers": [{ "globPattern": pattern }] });
            let registration = json!({
                "id": "watch",
                "method": "workspace/didChangeWatchedFiles",
                "registerOptions": options,
            });
            send(json!({
                "id": 1,
                "method": "client/registerCapability",
                "params": { "registrations": [registration] },
            }))?;
        }
        if method == "workspace/didChangeWatchedFiles" {
            let log = release.with_extension("changed");
            let mut log = File::options().create(true).append(true).open(log)?;
            let changes = message["params"]["changes"].as_array();
            for change in changes.into_iter().flatten() {
                let uri = change["uri"].as_str().unwrap_or_default();
                log.write_all(format!("{} {uri}\n", change["type"]).as_bytes())?;
            }
        }
        if method == "initialize" && reply == "slow-start" {
            wait_for(&release);
        }
        if id.is_null() {
            continue;
        }
        let params = &message["params"];
        if method == "textDocument/completion" {
            completions += 1;
            if reply == "prefixed" {
                send(json!({ "id": id, "result": [{ "label": "$some-name" }] }))?;
                continue;
            }
            if completions > 1 && reply == "then-completions" {
                let answer = json!({ "id": id, "result": result(method, params) });
                let release = release.clone();
                thread::spawn(move || {
                    wait_for(&release);
                    thread::sleep(Duration::from_millis(300));
                    send(answer)
                });
                continue;
            }
        }
        let Some(result) = held_result(method, params) else {
            send(json!({ "id": id, "result": result(method, params) }))?;
            continue;
        };
        let answer = match reply.as_str() {
            "error" => json!({ "id": id, "error": { "code": -32603, "message": "no idea" } }),
            "outdated-once" => {
                reply = "result".to_owned();
                json!({ "id": id, "error": { "code": -32801, "message": "content modified" } })
            }
            _ => json!({ "id": id, "result": result }),
        };
        let exit = reply == "exit";
        let release = release.clone();
        thread::spawn(move || {
            wait_for(&release);
            if exit {
                process::exit(1);
            }
            send(answer)
        });
    }
    Ok(())
}

fn wait_for(release: &Path) {
    while !release.exists() {
        thread::sleep(Duration::from_millis(5));
    }
}

/// The results that have to wait for the release file.
fn held_result(method: &str, params: &Value) -> Option<Value> {
    let result = match method {
        "completionItem/resolve" => {
            let mut item = params.clone();
            item["additionalTextEdits"] = json!([insert_at_start("import\n")]);
            item
        }
        "codeAction/resolve" => {
            let mut action = params.clone();
            action["edit"] = change(&params["data"], "action ");
            action
        }
        "textDocument/rename" => {
            let name = params["newName"].as_str().unwrap_or_default();
            change(&params["textDocument"]["uri"], &format!("{name} "))
        }
        "textDocument/rangeFormatting" => json!([insert_at_start("formatted ")]),
        "workspace/willRenameFiles" => change(&params["files"][0]["oldUri"], "from server "),
        _ => return None,
    };
    Some(result)
}

fn result(method: &str, params: &Value) -> Value {
    match method {
        "initialize" => json!({ "capabilities": {
            "textDocumentSync": 2,
            "completionProvider": { "resolveProvider": true },
            "codeActionProvider": { "resolveProvider": true },
            "renameProvider": true,
            "documentFormattingProvider": true,
            "documentRangeFormattingProvider": true,
            "workspace": { "fileOperations": {
                "willRename": { "filters": [{ "pattern": { "glob": "**" } }] },
            } },
        } }),
        "textDocument/completion" => json!([{ "label": "complete" }]),
        "textDocument/codeAction" => {
            json!([{ "title": "Act", "data": params["textDocument"]["uri"] }])
        }
        _ => Value::Null,
    }
}

fn change(uri: &Value, text: &str) -> Value {
    json!({ "changes": { uri.as_str().unwrap_or_default(): [insert_at_start(text)] } })
}

fn insert_at_start(text: &str) -> Value {
    let start = json!({ "line": 0, "character": 0 });
    json!({ "range": { "start": start, "end": start }, "newText": text })
}

fn read(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = value.parse().map_err(io::Error::other)?;
        }
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body)?))
}

fn send(mut message: Value) -> io::Result<()> {
    message["jsonrpc"] = json!("2.0");
    let body = message.to_string();
    let mut output = io::stdout().lock();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    output.flush()
}
