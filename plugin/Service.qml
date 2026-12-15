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
    card.frame = null
  }

  // Exercise the installed overlay without opening the microphone. Real
  // snapshots always take priority and keep their own session ordering.
  Commons.ShellIpc {
    target: "alexr1712.live-dictation"
    // The daemon checks the actual surface, not the number of CLI watchers.
    function observing(expected: string): bool {
      if (!watch.running || root.session < 0) return false
      return expected === "ready" || (root.opened && card.shown && !card.frame?.preview
                                      && String(root.session) === expected)
    }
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
    command: ["live-dictation", "watch", "--include-text"]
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
    shown: root.opened
    shownKeyboardFocus: WlrKeyboardFocus.None
    WlrLayershell.namespace: "live-dictation"
    // Hyprland reports reserved edges in logical pixels, in screen order.
    readonly property var reserved: targetMonitor?.lastIpcObject?.reserved ?? [0, 0, 0, 0]
    mask: Region {
      id: footprint
      x: card.x
      y: card.y
      width: card.shown ? card.width : 0
      height: card.shown ? card.height : 0
      radius: card.radius
    }
    BackgroundEffect.blurRegion: card.frosted ? footprint : null

    DictationCard {
      id: card
      readonly property real freeWidth: parent.width - window.reserved[0] - window.reserved[2]
      x: window.reserved[0] + Math.round((freeWidth - width) / 2)
      anchors.bottom: parent.bottom
      anchors.bottomMargin: Math.max(window.reserved[3] + gap(14), Math.min(parent.height / 8, bottomGap))
      availableHeight: parent.height - anchors.bottomMargin - window.reserved[1] - gap(12)
      width: Math.max(1, Math.min(implicitWidth, freeWidth - 24))
      shown: root.opened && window.contentRevealed
      busy: action.running
      blurAvailable: blur.available
      onRequest: command => {
        if (!shown || busy) return
        if (card.frame?.preview || root.session < 0) root.close()
        else action.exec(["live-dictation", command, "--session", String(root.session)])
      }
    }
  }
}
