//! Installs tools on this computer and tries whether they work.

use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use nelix_core::{config::default_lang_config, syntax::config::Configuration};
use nelix_loader::tools::script_name;
use nelix_stdx::Url;
use nelix_tools::{Cancel, Error, FormatterOption, Installer, Language, List, Platform, Store};
use serde_json::{Value, json};

use super::selected;
use crate::DynError;

/// Java servers take a while to start.
const START_TIMEOUT: Duration = Duration::from_secs(120);

/// A file that every formatter changes, by the language in `languages.toml`.
const SAMPLES: &[(&str, &str, &str)] = &[
    ("typescript", "sample.ts", "let  a = {b:1}\n"),
    ("javascript", "sample.js", "let  a = {b:1}\n"),
    ("lua", "sample.lua", "local  a = {b=1}\n"),
    ("html", "sample.html", "<p>a</p><div><p>b</p></div>\n"),
    ("css", "sample.css", "a{color:red}\n"),
    ("json", "sample.json", "{\"a\":1}\n"),
    ("yaml", "sample.yaml", "a:   1\n"),
];

/// Installs tools in an empty folder and starts them. A tool that has no build for this computer
/// is left out, but a missing toolchain is an error.
pub fn check(names: &[String]) -> Result<(), DynError> {
    let list = List::get();
    let dir = tempfile::tempdir()?;
    let platform = Platform::current();
    let config = default_lang_config();
    let installer = Installer {
        list,
        store: Store::new(dir.path().join("tools")),
        platform: platform.clone(),
        cancel: Cancel::default(),
        progress: &|_| {},
    };
    let mut failures = 0;
    let mut report = |what: &str, result: Result<(), DynError>| match result {
        Ok(()) => println!("{what}: ok"),
        Err(err) => {
            failures += 1;
            println!("{what}: FAILED: {err}");
        }
    };

    let mut installed = Vec::new();
    let mut unavailable = Vec::new();
    for tool in selected(list, names)?.iter().filter(|tool| !tool.runtime) {
        match list.check(tool, &platform) {
            Err(err @ (Error::NoBuild { .. } | Error::NeedsGlibc { .. })) => {
                println!("{}: left out: {err}", tool.name);
                unavailable.push(tool.name.as_str());
                continue;
            }
            _ => report(
                &format!("installing {} {}", tool.name, tool.version),
                installer
                    .install(&[&tool.name])
                    .map(|()| {
                        installed.push(tool.name.as_str());
                    })
                    .map_err(Into::into),
            ),
        }
    }

    let bin = installer.store.dir().join("bin");
    for language in &list.languages {
        let is_installed = |tool: &str| installed.contains(&tool);
        for option in language.servers.iter().chain(&language.linters) {
            if option.tools().all(is_installed) {
                let what = format!("{}: {}", language.name, option.server);
                report(&what, start_server(&bin, &config, &option.server));
            }
        }
        for option in &language.formatters {
            if option.tool.as_deref().is_some_and(is_installed) {
                let what = format!("{}: formatting with {}", language.name, option.name);
                report(&what, format_sample(&bin, language, option));
            }
        }
    }
    for tool in ["golangci-lint", "shellcheck", "shfmt"] {
        if installed.contains(&tool) {
            report(tool, run_program(&bin, tool));
        }
    }
    if failures > 0 {
        return Err(format!("{failures} checks failed").into());
    }
    Ok(())
}

fn command(bin: &Path, name: &str) -> Result<Command, DynError> {
    let mut command = Command::new(bin.join(script_name(name)));
    // Some servers start the other tools themselves.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(bin.to_owned()).chain(std::env::split_paths(&path));
    command.env("PATH", std::env::join_paths(dirs)?);
    Ok(command)
}

fn run_program(bin: &Path, name: &str) -> Result<(), DynError> {
    let output = command(bin, name)?.arg("--version").output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(())
}

fn format_sample(
    bin: &Path,
    language: &Language,
    option: &FormatterOption,
) -> Result<(), DynError> {
    let (_, name, text) = SAMPLES
        .iter()
        .find(|(id, ..)| language.ids.iter().any(|other| other == id))
        .ok_or("there is no sample")?;
    let dir = tempfile::tempdir()?;
    let file = dir.path().join(name);
    let file = file.to_string_lossy();
    let args = option
        .args
        .iter()
        .map(|arg| arg.replace("%{file_path_absolute}", &file));
    let mut child = command(bin, option.command.as_deref().unwrap_or_default())?
        .args(args)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no input")?
        .write_all(text.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    if output.stdout.is_empty() || output.stdout == text.as_bytes() {
        return Err("it didn't change the file".into());
    }
    Ok(())
}

/// Starts a language server and waits until it says what it can do.
fn start_server(bin: &Path, config: &Configuration, server: &str) -> Result<(), DynError> {
    let server = config
        .language_server
        .get(server)
        .ok_or("it isn't configured")?;
    let dir = tempfile::tempdir()?;
    let errors = dir.path().join("errors");
    let mut child = command(bin, &server.command)?
        .args(&server.args)
        .envs(&server.environment)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(File::create(&errors)?)
        .spawn()?;
    let mut input = child.stdin.take().ok_or("no input")?;
    let output = child.stdout.take().ok_or("no output")?;
    let (sender, receiver) = mpsc::channel();
    // It ends with the server.
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        while let Ok(message) = read_message(&mut output) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });
    let root = Url::from_file_path(dir.path()).map_err(|()| "the folder has no address")?;
    let root = root.as_str();
    let params = json!({
        "processId": std::process::id(),
        "rootUri": root,
        "workspaceFolders": [{ "uri": root, "name": "check" }],
        "initializationOptions": server.config,
        "capabilities": {},
    });
    send(
        &mut input,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": params }),
    )?;
    let result = loop {
        match receiver.recv_timeout(START_TIMEOUT) {
            Ok(message) if message["id"] == 1 && message["result"]["capabilities"].is_object() => {
                break Ok(());
            }
            Ok(message) if message["id"] == 1 => break Err(message.to_string().into()),
            Ok(_) => {}
            Err(err) => {
                let errors = std::fs::read_to_string(&errors).unwrap_or_default();
                break Err(format!("it didn't answer: {err}\n{errors}").into());
            }
        }
    };
    for message in [
        json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "shutdown" }),
        json!({ "jsonrpc": "2.0", "method": "exit" }),
    ] {
        send(&mut input, &message).ok();
    }
    drop(input);
    // Most stop by themselves now.
    thread::sleep(Duration::from_millis(500));
    child.kill().ok();
    child.wait()?;
    result
}

fn send(input: &mut impl Write, message: &Value) -> std::io::Result<()> {
    let message = message.to_string();
    write!(input, "Content-Length: {}\r\n\r\n{message}", message.len())?;
    input.flush()
}

fn read_message(output: &mut impl BufRead) -> Result<Value, DynError> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if output.read_line(&mut line)? == 0 {
            return Err("the server stopped".into());
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = value.trim().parse()?;
        } else if line.trim().is_empty() && length > 0 {
            break;
        }
    }
    let mut message = vec![0; length];
    output.read_exact(&mut message)?;
    Ok(serde_json::from_slice(&message)?)
}
