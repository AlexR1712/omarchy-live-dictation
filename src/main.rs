mod audio;
mod delivery;
mod engine;
mod ipc;
mod privacy;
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
    /// Print the project license and third-party notices offline
    License,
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
    /// Install a signed release, check availability or configure unattended installation
    Update {
        /// Check for a newer release without installing it
        #[arg(long, conflicts_with = "auto")]
        check: bool,
        /// Turn automatic installation on or off (default off)
        #[arg(long, value_parser = ["on", "off"])]
        auto: Option<String>,
    },
    /// Print a snapshot, then live snapshots until disconnected
    Watch(Output),
    /// Print a snapshot of the current session
    Status(Output),
    /// Approve a pending microphone request from the overlay
    Confirm(Guard),
    /// Stop active capture and require microphone consent on the next start
    Revoke,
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
    /// Paste the final text on stop if the original window is still focused
    #[arg(long)]
    auto_paste: bool,
    #[arg(long)]
    language: Option<Language>,
}

#[derive(clap::Args)]
struct Output {
    /// Include transcript text in the JSON output (private)
    #[arg(long)]
    include_text: bool,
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
    Confirm,
    Revoke,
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
    #[serde(default)]
    include_text: bool,
    #[serde(default)]
    auto_paste: bool,
    action: Action,
    session: Option<u64>,
    language: Option<Language>,
    #[serde(default)]
    desktop: delivery::Desktop,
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
    let command = Cli::parse().command;
    let include_text = matches!(&command, Watch(o) | Status(o) if o.include_text);
    let auto_paste = matches!(&command, Start(a) | Toggle(a) if a.auto_paste);
    let (action, session, language) = match command {
        License => {
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            writeln!(out, "Live Dictation for Omarchy — GPL-3.0-or-later")?;
            writeln!(out, "Copyright (C) 2026 Live Dictation contributors")?;
            writeln!(out, "This program comes with absolutely no warranty.\n")?;
            writeln!(out, "{}", include_str!("../LICENSE"))?;
            out.write_all(include_bytes!("../THIRD-PARTY-NOTICES.txt"))?;
            return Ok(());
        }
        Serve { language } => return ipc::serve(language).await,
        Transcribe {
            file,
            language,
            json,
        } => return audio::transcribe(file, language, json).await,
        Update { check, auto } => {
            use std::os::unix::process::CommandExt;
            let helper = env::current_exe()?.with_file_name("live-dictation-update");
            let mut updater = std::process::Command::new(helper);
            if check {
                updater.arg("--check");
            }
            if let Some(value) = auto {
                updater.args(["--auto", &value]);
            }
            return Err(updater.exec())
                .context("Install the desktop updater with scripts/desktop install");
        }
        Watch(_) => (Action::Watch, None, None),
        Revoke => (Action::Revoke, None, None),
        Confirm(g) => (Action::Confirm, g.session, None),
        Status(_) => (Action::Status, None, None),
        Start(a) => (Action::Start, a.guard.session, a.language),
        Toggle(a) => (Action::Toggle, a.guard.session, a.language),
        Stop(g) => (Action::Stop, g.session, None),
        Cancel(g) => (Action::Cancel, g.session, None),
        Copy(g) => (Action::Copy, g.session, None),
        Paste(g) => (Action::Paste, g.session, None),
        Dismiss(g) => (Action::Dismiss, g.session, None),
    };
    ipc::client(Request {
        include_text,
        auto_paste,
        action,
        session,
        language,
        desktop: delivery::Desktop::from_env(),
    })
    .await
}
