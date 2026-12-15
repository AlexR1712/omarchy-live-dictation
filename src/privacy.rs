// A session is valid only while the Omarchy desktop is unlocked and awake.
use crate::{delivery::Desktop, *};
use std::{
    fs,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{process::Command, time::timeout};

fn config() -> Result<PathBuf> {
    Ok(home("XDG_CONFIG_HOME", ".config")?.join("live-dictation"))
}

pub fn preference(name: &str) -> Result<bool> {
    Ok(config()?.join(name).try_exists()?)
}

pub fn allow_microphone() -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = config()?;
    fs::create_dir_all(&dir)?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join("microphone-allowed"))
        .context("Cannot save microphone permission")?;
    Ok(())
}

pub fn revoke_microphone() -> Result<()> {
    match fs::remove_file(config()?.join("microphone-allowed")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

pub fn review_app(class: Option<&str>) -> Result<bool> {
    let list = match fs::read_to_string(config()?.join("review-apps")) {
        Ok(list) => list,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    Ok(list
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .any(|name| class.is_none_or(|c| c.is_empty() || c.eq_ignore_ascii_case(name))))
}

fn uptime() -> Result<Duration> {
    let value = fs::read_to_string("/proc/uptime")?;
    let seconds = value
        .split_whitespace()
        .next()
        .context("Missing uptime")?
        .parse()?;
    Ok(Duration::try_from_secs_f64(seconds)?)
}

#[derive(Clone, Copy)]
pub struct Session {
    started: Instant,
    boot: Duration,
}

impl Session {
    pub fn new() -> Result<Self> {
        Ok(Self {
            started: Instant::now(),
            boot: uptime()?,
        })
    }

    // Linux uptime includes suspend time, monotonic time does not. Catch a
    // suspend/resume that happened entirely between desktop checks.
    fn resumed(self, boot: Duration, elapsed: Duration) -> bool {
        boot.saturating_sub(self.boot) > elapsed + Duration::from_millis(100)
    }

    pub async fn check_overlay(self, desktop: &Desktop, session: Option<u64>) -> Result<()> {
        let mut overlay = shell_command(desktop);
        let expected = session.map_or_else(|| "ready".into(), |id| id.to_string());
        overlay.args(["alexr1712.live-dictation", "observing", &expected]);
        let (checked, visible) = tokio::join!(self.check(desktop), reports(overlay, b"true"));
        checked?;
        ensure!(visible, "Live Dictation overlay unavailable");
        Ok(())
    }

    pub async fn check(self, desktop: &Desktop) -> Result<()> {
        let mut shell = shell_command(desktop);
        shell.args(["lock", "isLocked"]);
        let mut sleep = Command::new("busctl");
        sleep.args([
            "--system",
            "get-property",
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "PreparingForSleep",
        ]);
        let (unlocked, awake) = tokio::join!(reports(shell, b"false"), reports(sleep, b"b false"));
        ensure!(
            unlocked && awake && !self.resumed(uptime()?, self.started.elapsed()),
            "Cannot confirm an unlocked, awake Omarchy session"
        );
        Ok(())
    }
}

fn shell_command(desktop: &Desktop) -> Command {
    let mut shell = desktop.command("omarchy-shell");
    if env::var_os("OMARCHY_PATH").is_none() {
        shell.env("OMARCHY_PATH", "/usr/share/omarchy");
    }
    shell
}

async fn reports(mut command: Command, expected: &[u8]) -> bool {
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    matches!(timeout(Duration::from_millis(800), command.output()).await,
        Ok(Ok(output)) if output.status.success() && output.stdout.trim_ascii() == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suspend_between_polls() {
        let guard = Session {
            started: Instant::now(),
            boot: Duration::from_secs(750),
        };
        assert!(!guard.resumed(Duration::from_millis(751010), Duration::from_secs(1)));
        assert!(guard.resumed(Duration::from_secs(755), Duration::from_secs(1)));
    }
}
