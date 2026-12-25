//! Installs tools in the background, while the editor goes on.

use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use nelix_event::runtime_local;
use nelix_tools::{Cancel, Error, Installer, List, Platform, Progress, Stage, Store};
use nelix_view::{Editor, editor::ConfigEvent};

use crate::job;

type Jobs = Arc<Mutex<Vec<Job>>>;

runtime_local! {
    static JOBS: LazyLock<Jobs> = LazyLock::new(Jobs::default);
    static ENDED: AtomicUsize = AtomicUsize::new(0);
}

/// An installation that is running, or that failed.
#[derive(Clone)]
pub struct Job {
    /// What is being set up, such as the name of a language.
    pub name: String,
    pub state: State,
    cancel: Cancel,
}

#[derive(Clone)]
pub enum State {
    Running(Option<Progress>),
    Failed(String),
}

impl Job {
    /// The state in a few words.
    pub fn summary(&self) -> String {
        match &self.state {
            State::Failed(_) => "Failed".to_owned(),
            State::Running(None) => "Working".to_owned(),
            State::Running(Some(Progress { tool, stage })) => match stage {
                Stage::Waiting => "Waiting for another Nelix".to_owned(),
                Stage::Downloading {
                    received,
                    total: Some(total),
                } if *total > 0 => {
                    let percent = (received * 100 / total).min(100);
                    format!("Downloading {tool} {percent}%")
                }
                Stage::Downloading { received, .. } => {
                    format!("Downloading {tool} {}", format_size(*received))
                }
                Stage::Unpacking => format!("Unpacking {tool}"),
                Stage::Building => format!("Building {tool}"),
            },
        }
    }
}

/// The last job for something, unless it is done.
pub fn job(name: &str) -> Option<Job> {
    let jobs = JOBS.lock().unwrap();
    jobs.iter().find(|job| job.name == name).cloned()
}

/// Stops a running job, or forgets a failed one.
pub fn cancel(name: &str) {
    let mut jobs = JOBS.lock().unwrap();
    jobs.retain(|job| {
        if job.name != name {
            return true;
        }
        job.cancel.cancel();
        // A running job is removed when it has stopped.
        matches!(job.state, State::Running(_))
    });
}

/// A counter that changes when a job ends.
pub fn generation() -> usize {
    ENDED.load(Ordering::Relaxed)
}

/// What to do with tools.
pub enum Work {
    Install(Vec<String>),
    Remove(Vec<String>),
    RollBack(String),
}

impl Work {
    fn tools(&self) -> &[String] {
        match self {
            Self::Install(tools) | Self::Remove(tools) => tools,
            Self::RollBack(tool) => std::slice::from_ref(tool),
        }
    }

    fn run(&self, installer: &Installer) -> Result<(), Error> {
        let tools: Vec<_> = self.tools().iter().map(String::as_str).collect();
        match self {
            Self::Install(_) => installer.install(&tools),
            Self::Remove(_) => Ok(installer.store.remove(&tools)?),
            Self::RollBack(tool) => {
                installer.store.roll_back(tool)?;
                Ok(())
            }
        }
    }
}

/// Changes tools and then calls `finish` in the editor. If that succeeds too, the config is read
/// again, so that the open files use what is there now.
pub fn start(
    editor: &mut Editor,
    name: String,
    work: Work,
    finish: impl FnOnce(&mut Editor) -> anyhow::Result<()> + Send + 'static,
) {
    let jobs = JOBS.clone();
    let cancel = Cancel::default();
    {
        let mut jobs = jobs.lock().unwrap();
        if jobs
            .iter()
            .any(|job| job.name == name && matches!(job.state, State::Running(_)))
        {
            return;
        }
        jobs.retain(|job| job.name != name);
        jobs.push(Job {
            name: name.clone(),
            state: State::Running(None),
            cancel: cancel.clone(),
        });
    }
    let done = match work {
        Work::Install(_) => {
            editor.set_status(format!("Setting up {name} in the background"));
            format!("{name} is ready")
        }
        Work::Remove(_) => {
            // Windows doesn't delete a program that runs.
            stop_servers(editor, work.tools());
            if List::get().tool(&name).is_some() {
                format!("{name} was removed")
            } else {
                format!("{name} is off now")
            }
        }
        Work::RollBack(_) => format!("Went back to the earlier version of {name}"),
    };

    let runtime = tokio::runtime::Handle::current();
    // The runtime would wait for a blocking task when the editor exits. What is left of a download
    // is removed by the next one.
    std::thread::spawn(move || {
        let _guard = runtime.enter();
        let progress = {
            let (jobs, name) = (jobs.clone(), name.clone());
            move |progress| {
                let mut jobs = jobs.lock().unwrap();
                if let Some(job) = jobs.iter_mut().find(|job| job.name == name) {
                    job.state = State::Running(Some(progress));
                }
                nelix_event::request_redraw();
            }
        };
        let installer = Installer {
            list: List::get(),
            store: Store::open(),
            platform: Platform::current(),
            cancel,
            progress: &progress,
        };
        let result = work.run(&installer);
        job::dispatch_blocking(move |editor, _| {
            let result = result.and_then(|()| finish(editor).map_err(Error::from));
            let mut jobs = jobs.lock().unwrap();
            jobs.retain(|job| job.name != name);
            match result {
                Ok(()) => {
                    // They are started again with the config.
                    stop_servers(editor, work.tools());
                    editor.config_events.0.send(ConfigEvent::Refresh).ok();
                    editor.set_status(done);
                }
                Err(Error::Cancelled) => editor.set_status(format!("{name} was cancelled")),
                Err(err) => {
                    let message = err.to_string();
                    editor.set_error(format!("{name}: {message}"));
                    jobs.push(Job {
                        name,
                        state: State::Failed(message),
                        cancel: Cancel::default(),
                    });
                }
            }
            ENDED.fetch_add(1, Ordering::Relaxed);
        });
    });
}

/// Stops the language servers that come from these tools, but lets them start again.
fn stop_servers(editor: &mut Editor, tools: &[String]) {
    let list = List::get();
    let commands: Vec<_> = tools
        .iter()
        .filter_map(|name| list.tool(name))
        .flat_map(|tool| tool.commands.keys())
        .collect();
    let loader = editor.syn_loader.load();
    let names: Vec<_> = loader
        .language_server_configs()
        .iter()
        .filter(|(_, server)| commands.contains(&&server.command))
        .map(|(name, _)| name.clone())
        .collect();
    for name in names {
        editor.stop_language_server(&name);
        editor.language_servers.allow_start(&name);
    }
}

/// A number of bytes, as people write it.
pub fn format_size(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} kB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn sizes_are_short() {
        assert_eq!(format_size(0), "0 kB");
        assert_eq!(format_size(1), "1 kB");
        assert_eq!(format_size(52_345_678), "52 MB");
        assert_eq!(format_size(1_250_000_000), "1.2 GB");
    }
}
