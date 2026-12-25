//! Offers to set up a language when one of its files is opened for the first time.

use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{LazyLock, Mutex},
};

use nelix_event::{register_hook, runtime_local};
use nelix_loader::{
    config_file::{ConfigFile, keys},
    workspace_trust::TrustQuery,
};
use nelix_tools::{Language, List};
use nelix_view::{
    DocumentId, Editor,
    editor::{ConfigEvent, settings::Setting},
    events::DocumentDidOpen,
    handlers::Handlers,
};

use crate::{
    config::saving,
    job,
    language_setup::{self, Choices, install},
    ui,
};

const ID: &str = "language-setup-select";

runtime_local! {
    /// The languages that were offered in this session.
    static OFFERED: LazyLock<Mutex<BTreeSet<&'static str>>> = LazyLock::new(Mutex::default);
}

pub(super) fn register_hooks(_handlers: &Handlers) {
    register_hook!(move |event: &mut DocumentDidOpen<'_>| {
        offer(event.editor, event.doc);
        Ok(())
    });
}

/// Offers to set up the language of a document, unless it has a server, can't be set up here or
/// was offered before.
pub(super) fn offer(editor: &Editor, doc: DocumentId) {
    let config = editor.config();
    if !config.lsp.enable || !config.lsp.offer_setup {
        return;
    }
    let Some(language) = language_without_server(editor, doc) else {
        return;
    };
    let choices = Choices::recommended(language);
    if OFFERED.lock().unwrap().contains(language.name.as_str())
        || install::job(&language.name).is_some()
        || language_setup::can_install(&choices.tools()).is_err()
        || is_declined(language)
    {
        return;
    }
    let tools = choices.missing_tools(&language_setup::is_there);
    let message = format!(
        "Set up {}?\n\nNelix can install {} for it, to find mistakes, complete code and more. \
         You can change this later with :settings.",
        language.name,
        language_setup::describe_download(&tools),
    );
    job::dispatch_blocking(move |_, compositor| {
        // Two questions at once would be confusing. The other file can be opened again.
        if compositor.find_id::<ui::Select<Answer>>(ID).is_some() {
            return;
        }
        OFFERED.lock().unwrap().insert(&language.name);
        let answers = [
            Answer::SetUp(language),
            Answer::NotNow,
            Answer::Never(language),
            Answer::NeverAny,
        ];
        let select = ui::Select::new(message, answers, (), |editor, answer, event| {
            if event == ui::PromptEvent::Validate {
                apply(editor, answer);
            }
        });
        compositor.push(Box::new(select.with_id(ID)));
    });
}

/// The language of a document, if Nelix can set it up and the config names servers for it, but none
/// of them is on this computer.
fn language_without_server(editor: &Editor, doc: DocumentId) -> Option<&'static Language> {
    let doc = editor.document(doc)?;
    let config = doc.language_config()?;
    let language = List::get().language(&config.language_id)?;
    // Without any, the language was switched off.
    if config.language_servers.is_empty() {
        return None;
    }
    let loader = editor.syn_loader.load();
    let servers = loader.language_server_configs();
    let mut names = config.language_servers.iter().map(|server| &server.name);
    let has_server = names.any(|name| {
        let server = servers.get(name);
        let server = server.filter(|_| !language_setup::is_linter(language, name));
        server.is_some_and(|server| language_setup::is_there(&server.command))
    });
    let trust = &editor.workspace_trust;
    let is_trusted = trust
        .query(doc.workspace_root(), TrustQuery::Lsp)
        .is_trusted();
    (!has_server && is_trusted).then_some(language)
}

enum Answer {
    SetUp(&'static Language),
    NotNow,
    Never(&'static Language),
    NeverAny,
}

impl ui::menu::Item for Answer {
    type Data = ();

    fn format(&self, _data: &Self::Data) -> tui::widgets::Row<'_> {
        match self {
            Self::SetUp(_) => "Set up".into(),
            Self::NotNow => "Not now".into(),
            Self::Never(language) => format!("Never for {}", language.name).into(),
            Self::NeverAny => "Never for any language".into(),
        }
    }
}

fn apply(editor: &mut Editor, answer: &Answer) {
    let result = match answer {
        Answer::SetUp(language) => {
            let choices = Choices::recommended(language);
            let file = nelix_loader::lang_config_file();
            language_setup::set_up(editor, language, choices, file);
            Ok(())
        }
        Answer::NotNow => Ok(()),
        Answer::Never(language) => decline(language),
        Answer::NeverAny => never_offer(editor),
    };
    if let Err(err) = result {
        editor.set_error(err.to_string());
    }
}

fn never_offer(editor: &mut Editor) -> anyhow::Result<()> {
    const NAME: &str = "lsp.offer-setup";
    debug_assert!(Setting::find(NAME).is_some());
    let steps = keys(&format!("editor.{NAME}"));
    saving::edit(editor, &nelix_loader::config_file(), |file| {
        file.set(&steps, &false.into())
    })?;
    let config = editor.pending_config().with_setting(NAME, false.into())?;
    let event = ConfigEvent::Update(Box::new(config));
    editor.config_events.0.send(event)?;
    Ok(())
}

/// The answers are kept apart from the settings, which would only get longer with them.
fn declined_file() -> PathBuf {
    nelix_loader::tools::dir().join("declined.toml")
}

fn is_declined(language: &Language) -> bool {
    ConfigFile::read(declined_file()).is_ok_and(|file| file.keys_of(&[]).contains(&language.name))
}

/// Doesn't offer to set up a language again.
pub fn decline(language: &Language) -> anyhow::Result<()> {
    let step = nelix_loader::config_file::Step::Key(language.name.clone());
    nelix_loader::config_file::edit(&declined_file(), |file| {
        file.set(std::slice::from_ref(&step), &true.into())
    })?;
    Ok(())
}
