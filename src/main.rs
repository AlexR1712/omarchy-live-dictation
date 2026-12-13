mod audio;
mod delivery;
mod engine;
mod ipc;
mod service;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use std::{
    env,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Parser)]
#[command(version, about = "Local live dictation for Omarchy")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the private per-user service in the foreground
    Serve {
        #[arg(long, default_value = "auto")]
        language: Language,
    },
    /// Recognize a local audio file offline. No microphone, clipboard or service.
    Transcribe {
        file: PathBuf,
        #[arg(long, default_value = "auto")]
        language: Language,
        /// Emit newline-delimited partial and final JSON results
        #[arg(long)]
        json: bool,
    },
    /// Print a snapshot, then live snapshots until disconnected
    Watch,
    /// Print a snapshot of the current session
    Status,
    /// Begin a new recording
    Start(Start),
    /// Begin recording or finalize the current recording
    Toggle(Start),
    /// Stop recording and refine the transcript
    Stop(Guard),
    /// Discard a session, including work in progress
    Cancel(Guard),
    /// Copy the completed text
    Copy(Guard),
    /// Copy and paste into the original Hyprland window if still focused
    Paste(Guard),
    /// Close the finished overlay
    Dismiss(Guard),
}

#[derive(Clone, Copy, ValueEnum, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Language {
    Auto,
    En,
    Es,
    It,
    Pt,
}

impl Language {
    fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Es => "es",
            Self::It => "it",
            Self::Pt => "pt",
        }
    }
}

#[derive(clap::Args)]
struct Start {
    #[command(flatten)]
    guard: Guard,
    #[arg(long)]
    language: Option<Language>,
}

#[derive(clap::Args)]
struct Guard {
    /// Ignore actions from a stale overlay
    #[arg(long)]
    session: Option<u64>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Action {
    Watch,
    Status,
    Start,
    Toggle,
    Stop,
    Cancel,
    Copy,
    Paste,
    Dismiss,
}

#[derive(Serialize, Deserialize)]
struct Request {
    action: Action,
    session: Option<u64>,
    language: Option<Language>,
}

fn home(key: &str, fallback: &str) -> Result<PathBuf> {
    if let Some(path) = env::var_os(key).filter(|s| !s.is_empty()) {
        return Ok(path.into());
    }
    Ok(PathBuf::from(env::var_os("HOME").context("Missing HOME")?).join(fallback))
}

fn models() -> Result<PathBuf> {
    if let Some(path) = env::var_os("LIVE_DICTATION_MODELS").filter(|s| !s.is_empty()) {
        return Ok(path.into());
    }
    Ok(home("XDG_DATA_HOME", ".local/share")?.join("live-dictation/models"))
}

fn millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    use Command::*;
    let (action, session, language) = match Cli::parse().command {
        Serve { language } => return ipc::serve(language).await,
        Transcribe {
            file,
            language,
            json,
        } => return audio::transcribe(file, language, json).await,
        Watch => (Action::Watch, None, None),
        Status => (Action::Status, None, None),
        Start(a) => (Action::Start, a.guard.session, a.language),
        Toggle(a) => (Action::Toggle, a.guard.session, a.language),
        Stop(g) => (Action::Stop, g.session, None),
        Cancel(g) => (Action::Cancel, g.session, None),
        Copy(g) => (Action::Copy, g.session, None),
        Paste(g) => (Action::Paste, g.session, None),
        Dismiss(g) => (Action::Dismiss, g.session, None),
    };
    ipc::client(Request {
        action,
        session,
        language,
    })
    .await
}
