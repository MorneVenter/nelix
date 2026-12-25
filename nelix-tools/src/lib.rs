//! Installs language servers, formatters and linters.
//!
//! [`List`] says which tools there are, [`Store`] knows what is installed, and [`Installer`]
//! changes that. Everything here blocks, so the editor runs it on another thread.

mod download;
mod go;
mod install;
mod list;
mod npm;
mod platform;
mod store;
mod unpack;

pub use download::{Cancel, hash_download};
pub use install::{Installer, Progress, Stage};
pub use list::{Command, Download, FormatterOption, Language, List, Program, ServerOption, Tool};
pub use npm::Lock;
pub use platform::Platform;
pub use store::{Installed, Store};

/// Why a tool can't be installed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cancelled")]
    Cancelled,
    #[error(
        "There is no build of {tool} for this computer. Install it another way and Nelix will use it"
    )]
    NoBuild { tool: String },
    #[error(
        "The build of {tool} doesn't run on this kind of Linux. Install it with your package \
         manager and Nelix will use it"
    )]
    NeedsGlibc { tool: String },
    #[error("{tool} needs {program}. Install it from {homepage} and try again")]
    MissingProgram {
        tool: String,
        program: String,
        homepage: String,
    },
    #[error("{0:#}")]
    Other(#[from] anyhow::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
