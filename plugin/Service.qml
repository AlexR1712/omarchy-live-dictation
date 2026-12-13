import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.Commons as Commons
import qs.Ui
import "Snapshot.js" as Snapshot

Item {
  id: root

  property double session: -1
  property double seq: -1
  property bool opened: false

  function receive(line) {
    const next = Snapshot.parse(line, session, seq)
    if (!next) return
    previewTimeout.stop()
    reconnect.interval = 500
    session = next.session
    seq = next.seq
    if (next.state === "idle" || next.state === "cancelled") {
      close()
      return
    }
    card.frame = next
    opened = true
  }

  function close() {
    previewTimeout.stop()
    opened = false
    if (card.opacity === 0) card.frame = null
  }

  // Exercise the installed overlay without opening the microphone. Real
  // snapshots always take priority and keep their own session ordering.
  Commons.ShellIpc {
    target: "alexr1712.live-dictation"
    function preview(): string {
      if (root.opened || root.session < 0) return "busy"
      card.frame = { preview: true, state: "listening", text: "Live Dictation · Demo",
                     language: "auto", automatic: true, level: 0.45 }
      root.opened = true
      previewTimeout.start()
      return "ok"
    }
  }

  Timer {
    id: previewTimeout
    interval: 4000
    onTriggered: root.close()
  }

  // A dead watcher must never leave the microphone looking live. The next
  // connection can be to a fresh daemon, so reset ordering for its snapshot.
  Process {
    id: watch
    command: ["live-dictation", "watch"]
    running: true
    stdout: SplitParser { onRead: line => root.receive(line) }
    onExited: {
      previewTimeout.stop()
      root.session = -1
      root.seq = -1
      if (root.opened) card.frame = { state: "disconnected" }
      reconnect.restart()
    }
  }

  Timer {
    id: reconnect
    interval: 500
    onTriggered: {
      interval = Math.min(15000, interval * 2)
      watch.running = true
    }
  }

  Process { id: action }

  // Ask only at startup and on compositor changes. A disabled or unknown
  // Hyprland blur setting leaves the panel opaque.
  Process {
    id: blur
    property bool available: false
    running: true
    command: ["hyprctl", "getoption", "decoration:blur:enabled", "-j"]
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        try { blur.available = JSON.parse(text).bool === true }
        catch (_) { blur.available = false }
      }
    }
  }
  Connections {
    target: Hyprland
    function onRawEvent(event) {
      if (event.name === "configreloaded") blur.running = true
    }
  }

  OverlayWindow {
    id: window
    shown: root.opened || card.opacity > 0
    shownKeyboardFocus: WlrKeyboardFocus.None
    WlrLayershell.namespace: "live-dictation"
    // Region.item does not track a transform-only scale animation.
    mask: Region {
      id: footprint
      width: card.shown ? Math.round(card.width * card.scale) : 0
      height: card.shown ? Math.round(card.height * card.scale) : 0
      x: card.x + (card.width - width) / 2
      y: card.y + card.height - height
      radius: card.radius
    }
    BackgroundEffect.blurRegion: card.frosted ? footprint : null

    DictationCard {
      id: card
      anchors.horizontalCenter: parent.horizontalCenter
      anchors.bottom: parent.bottom
      anchors.bottomMargin: Math.min(parent.height / 8, bottomGap)
      width: Math.max(1, Math.min(implicitWidth, parent.width - 24))
      shown: root.opened && window.contentRevealed
      busy: action.running
      blurAvailable: blur.available
      onOpacityChanged: if (!root.opened && opacity === 0) frame = null
      onRequest: command => {
        if (!shown || busy) return
        if (card.frame?.preview || root.session < 0) root.close()
        else action.exec(["live-dictation", command, "--session", String(root.session)])
      }
    }
  }
}
