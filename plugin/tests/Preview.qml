import QtQuick
import Quickshell
import qs.Commons
import qs.Dictation
import "Dictation/Snapshot.js" as Snapshot

ShellRoot {
  id: root
  function find(item, name) {
    if (item.objectName === name) return item
    for (const child of item.children) {
      const found = find(child, name)
      if (found) return found
    }
    return null
  }
  function check(ok, message) {
    if (!ok) console.error("TEST_FAIL: " + message)
  }
  function snapshot(phase, text = "") {
    return Snapshot.parse(JSON.stringify({
      v: 1, session: 3, seq: 2, state: phase, text, mode: "auto", language: text ? "es" : "auto", confirmed: !!text, level: 0.85, can_paste: true
    }), 3, 1)
  }

  FloatingWindow {
    implicitWidth: 700
    implicitHeight: 400
    color: "transparent"
    DictationCard {
      id: card
      property string lastRequest: ""
      onRequest: command => lastRequest = command
      anchors.centerIn: parent
      blurAvailable: true
      width: Number(Quickshell.env("CARD_WIDTH")) || implicitWidth
      LayoutMirroring.enabled: I18n.rightToLeft
      LayoutMirroring.childrenInherit: true
    }
  }

  Timer {
    interval: 500
    running: true
    repeat: true
    property int stage: 0
    onTriggered: {
      if (stage === 0) {
        Style.reduceMotion = true
        root.check(!card.frosted, "opaque reduced-effects fallback")
        card.blurAvailable = false
        Style.reduceMotion = !!Quickshell.env("REDUCED")
        const markup = "<b>literal</b> <img src='file:///nonexistent'>"
        const message = root.snapshot("listening", markup)
        const line = JSON.stringify(Object.assign({ v: 1 }, message))
        root.check(!Snapshot.parse(line, 4, 0), "older session")
        root.check(!Snapshot.parse(line, 3, 2), "out of order")
        root.check(!Snapshot.parse("junk", 0, 0), "malformed")
        root.check(!message.canPaste && root.snapshot("completed").canPaste, "paste guard")
        root.check(root.snapshot("finalizing").level === 0, "level reset")
        card.shown = true
        card.frame = root.snapshot("listening")
        const badge = root.find(card, "languageBadge")
        root.check(badge.visible && badge.text.length > 0 && !badge.text.includes("ES"), "auto before detection")
        card.frame = message
        root.check(badge.text.includes("ES"), "show detected language")
        const words = root.find(card, "transcript")
        root.check(words.textFormat === TextEdit.PlainText && words.text === markup, "plain text")
        card.frame = root.snapshot("listening", "Replacement")
        root.check(words.text === "Replacement", "atomic replacement")

        const primary = root.find(card, "primaryAction")
        const close = root.find(card, "closeAction")
        primary.clicked()
        root.check(primary.visible && card.lastRequest === "stop", "stop while recording")
        card.frame = root.snapshot("finalizing", "Replacement")
        close.clicked()
        root.check(!primary.visible && card.lastRequest === "cancel", "cancel during refinement")
        card.frame = root.snapshot("completed", "Words")
        const copy = root.find(card, "copyAction")
        copy.clicked()
        root.check(copy.visible && card.lastRequest === "copy", "copy with a destination")
        primary.clicked()
        root.check(primary.visible && card.lastRequest === "paste", "explicit paste")
        card.frame = Object.assign(root.snapshot("completed", "Words"), { canPaste: false })
        primary.clicked()
        root.check(!copy.visible && card.lastRequest === "copy", "single copy without a destination")
        card.frame = {state: "disconnected"}
        root.check(!primary.visible && !copy.visible && close.visible, "disconnected actions")
        card.frame = Object.assign(root.snapshot("error"), { error: markup })
        primary.clicked()
        root.check(words.text === markup && card.lastRequest === "start", "error and retry")
        close.clicked()
        root.check(card.lastRequest === "dismiss", "dismiss the error")

        const phase = Quickshell.env("PHASE") || "listening"
        const text = Quickshell.env("WORDS") || "Nos vemos mañana a las nueve en la plaza. Llevaré café para todos."
        card.frame = phase === "disconnected" ? { state: phase }
          : root.snapshot(phase, Quickshell.env("EMPTY") ? "" : text)
        root.find(card, "voiceHistory").history = [0.05, 0.12, 0.31, 0.73, 0.56, 0.17, 0.1, 0.35, 0.8, 0.5, 0.45, 0.3, 0.13, 0.24, 0.59, 0.31, 0.13]
      } else {
        stop()
        card.grabToImage(result => {
          result.saveToFile(Quickshell.env("PREVIEW_PATH"))
          Qt.quit()
        })
      }
      stage++
    }
  }
}
