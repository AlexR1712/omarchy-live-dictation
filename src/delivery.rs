use crate::*;
use std::{process::Stdio, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    process::Command,
    time::{sleep, timeout},
};

#[derive(Clone, Deserialize, PartialEq, Eq)]
pub struct Window {
    address: String,
    pid: i64,
    #[serde(default)]
    pub class: Option<String>,
}

/// The compositor a client runs in. The systemd service can start before
/// Hyprland exports its environment to the user manager and then never sees
/// it, so clients forward these values with each request.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Desktop {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hyprland: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wayland: Option<String>,
}

const HYPRLAND: &str = "HYPRLAND_INSTANCE_SIGNATURE";
const WAYLAND: &str = "WAYLAND_DISPLAY";

impl Desktop {
    pub fn from_env() -> Self {
        let var = |key| env::var(key).ok();
        Self {
            hyprland: var(HYPRLAND),
            wayland: var(WAYLAND),
        }
        .valid()
    }

    /// Requests are bounded to 1 KiB. Drop values that cannot be a Hyprland
    /// instance signature or a Wayland socket name or path.
    pub fn valid(self) -> Self {
        let fits = |s: &String| !s.is_empty() && s.len() <= 255;
        Self {
            hyprland: self.hyprland.filter(|s| {
                fits(s)
                    && s != "."
                    && s != ".."
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            }),
            wayland: self
                .wayland
                .filter(|s| fits(s) && s.bytes().all(|b| b.is_ascii_graphic())),
        }
    }

    /// Prefer the values of the current request, then those of the session.
    pub fn or(self, fallback: &Self) -> Self {
        Self {
            hyprland: self.hyprland.or_else(|| fallback.hyprland.clone()),
            wayland: self.wayland.or_else(|| fallback.wayland.clone()),
        }
    }

    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        if let Some(value) = &self.hyprland {
            command.env(HYPRLAND, value);
        }
        if let Some(value) = &self.wayland {
            command.env(WAYLAND, value);
        }
        command.kill_on_drop(true);
        command
    }
}

pub async fn focused(desktop: &Desktop) -> Option<Window> {
    let output = timeout(
        Duration::from_millis(400),
        desktop
            .command("hyprctl")
            .args(["activewindow", "-j"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let w: Window = serde_json::from_slice(&output.stdout).ok()?;
    (output.status.success() && w.pid > 0 && w.address.starts_with("0x") && w.address != "0x0")
        .then_some(w)
}

async fn check(target: &Window, desktop: &Desktop) -> Result<()> {
    ensure!(
        focused(desktop).await.as_ref() == Some(target),
        "Focus changed. Return to the original window or use Copy."
    );
    Ok(())
}

pub async fn deliver(
    text: &str,
    paste: bool,
    target: Option<&Window>,
    desktop: &Desktop,
    session: privacy::Session,
    private: bool,
) -> Result<()> {
    let destination = if paste {
        let w = target.context("Original window unavailable. Use Copy.")?;
        check(w, desktop).await?;
        Some(w)
    } else {
        None
    };
    session.check(desktop).await?;
    let mut command = desktop.command("wl-copy");
    command.arg("--sensitive");
    if private {
        command.arg("--paste-once");
    }
    let mut copy = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot start wl-copy")?;
    copy.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .await
        .context("Cannot write to clipboard")?;
    ensure!(
        copy.wait().await?.success(),
        "Copy failed. Check the Wayland clipboard."
    );
    if let Some(w) = destination {
        sleep(Duration::from_millis(150)).await;
        session.check(desktop).await?;
        check(w, desktop).await?;
        let output = desktop
            .command("hyprctl")
            .args(["dispatch", "o.universal_paste"])
            .stdin(Stdio::null())
            .output()
            .await
            .context("Cannot contact Hyprland")?;
        ensure!(
            output.status.success() && output.stdout.trim_ascii() == b"ok",
            "Paste failed. Text copied to clipboard."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(hyprland: &str, wayland: &str) -> Desktop {
        Desktop {
            hyprland: Some(hyprland.into()),
            wayland: Some(wayland.into()),
        }
    }

    #[test]
    fn forwarded_desktop_reaches_helpers() {
        let command = desktop("abc_1765_123.4-x", "wayland-1").command("hyprctl");
        let envs: Vec<_> = command.as_std().get_envs().collect();
        assert!(envs.contains(&(HYPRLAND.as_ref(), Some("abc_1765_123.4-x".as_ref()))));
        assert!(envs.contains(&(WAYLAND.as_ref(), Some("wayland-1".as_ref()))));
        // Without forwarded values the helper inherits the service environment.
        let inherited = Desktop::default().command("wl-copy");
        assert_eq!(inherited.as_std().get_envs().count(), 0);
    }

    #[test]
    fn invalid_desktop_values_are_dropped() {
        for (hyprland, wayland) in [
            ("../other", "wayland 1"),
            ("..", "wayland-1\n"),
            ("", ""),
            (&"a".repeat(256), &"w".repeat(256)),
        ] {
            assert_eq!(desktop(hyprland, wayland).valid(), Desktop::default());
        }
        let absolute = desktop("sig", "/run/user/1000/wayland-1").valid();
        assert_eq!(absolute, desktop("sig", "/run/user/1000/wayland-1"));
    }

    #[test]
    fn request_values_take_precedence() {
        let session = desktop("old", "wayland-0");
        let request = Desktop {
            hyprland: Some("new".into()),
            wayland: None,
        };
        assert_eq!(request.or(&session), desktop("new", "wayland-0"));
        assert_eq!(Desktop::default().or(&session), session);
    }
}
