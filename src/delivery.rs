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
}

pub async fn focused() -> Option<Window> {
    let output = timeout(
        Duration::from_millis(400),
        Command::new("hyprctl")
            .args(["activewindow", "-j"])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let w: Window = serde_json::from_slice(&output.stdout).ok()?;
    (output.status.success() && w.pid > 0 && w.address.starts_with("0x") && w.address != "0x0")
        .then_some(w)
}

async fn check(target: &Window) -> Result<()> {
    ensure!(
        focused().await.as_ref() == Some(target),
        "Focus changed. Return to the original window or use Copy."
    );
    Ok(())
}

pub async fn deliver(text: &str, paste: bool, target: Option<&Window>) -> Result<()> {
    let destination = if paste {
        let w = target.context("Original window unavailable. Use Copy.")?;
        check(w).await?;
        Some(w)
    } else {
        None
    };
    let mut copy = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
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
        check(w).await?;
        let output = Command::new("hyprctl")
            .args(["dispatch", "o.universal_paste"])
            .kill_on_drop(true)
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
