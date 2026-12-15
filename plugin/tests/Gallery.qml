import QtQuick
import Quickshell
import qs.Commons
import qs.Dictation
import "Dictation/Snapshot.js" as Snapshot

// The same frames drive both visual checks and native captures, offscreen.
ShellRoot {
  id: root
  readonly property string output: Quickshell.env("GALLERY_PATH")
  readonly property int limit: Number(Quickshell.env("CARD_WIDTH")) || 1200
  readonly property string sample: "See you tomorrow. Nos vemos a las nueve."
  readonly property string paragraph: "Primero vamos a revisar los cambios en la aplicación. Then we can send the notes to the team. "
  readonly property string warning: "Focus changed. Return to the original window or use Copy."
  readonly property var cases: [
    ["01-start", "starting", ""],
    ["02-silence", "listening", ""],
    ["03-short", "listening", "Sí."],
    ["04-phrase", "listening", sample],
    ["05-long", "listening", paragraph.repeat(9) + "Última línea."],
    ["06-finish", "finalizing", sample],
    ["07-finish-empty", "finalizing", ""],
    ["08-ready", "completed", sample],
    ["09-copy", "completed", "Mañana.", { can_paste: false, mode: "es" }],
    ["10-warning", "completed", paragraph, { error: warning }],
    ["11-failure", "error", "", { error: "Microphone disconnected. Check PipeWire and the default input." }],
    ["12-disconnected", "disconnected", ""],
    ["13-empty", "completed", ""],
    ["14-recover", "completed", paragraph.repeat(32), { error: "No audio received for 5 seconds. Review the recovered text." }],
    ["15-rtl", "listening", "سنتحدث عن المشروع غدًا."],
    ["16-unbroken", "listening", "Contacto: bartholomew.fitzgerald@northwind-industries-holdings.example.com"],
    ["17-demo", "listening", "Live Dictation · Demo", { language: "auto", confirmed: false }],
    ["18-fallback", "error", ""],
    ["19-manual", "listening", "Buongiorno!", { language: "it", mode: "it" }],
    ["20-mixed", "listening", "Next meeting at 10:30. نلتقي غدًا"],
    ["21-no-speech", "error", "", { error: "No speech detected" }],
    ["22-paste", "completed", sample, { error: "Paste failed. Text copied to clipboard." }],
    ["23-error-long", "error", "", { error: ("Missing model in ~/.local/share/live-dictation/models/. " +
      "Check the path and run scripts/models to reinstall. ").repeat(4) }],
    ["24-loud", "listening", "Él pidió café para Đặng Thị Ngọc Hân.", { level: 1, auto_paste: true }],
    ["25-warning-copy", "completed", "Notas de la reunión", {error: warning, can_paste: false}],
    ["26-delivery", "finalizing", paragraph.repeat(5), { auto_paste: true }],
    ["27-consent", "consent", "", { can_paste: false }]
  ]
  function find(item, name) {
    if (item.objectName === name) return item
    for (const child of item.children) {
      const found = find(child, name)
      if (found) return found
    }
    return null
  }
  function frame(i) {
    const [, state, text, overrides] = cases[i]
    if (state === "disconnected") return { state }
    return Snapshot.parse(JSON.stringify(Object.assign({
      v: 1, session: 3, seq: i + 1, state, text, mode: "auto",
      language: text ? "es" : "auto", confirmed: !!text,
      level: text ? 0.8 : 0, can_paste: true
    }, overrides || {})), -1, -1)
  }
  function show(i) {
    card.frame = frame(i)
    card.shown = true
    card.busy = i === 25
    find(card, "voiceHistory").history = card.frame.level > 0
      ? [0.16, 0.32, 0.68, 0.45, 0.22, 0.61, 0.18, 0.08, 0.26, 0.74, 0.88, 0.31, 0.2, 0.56, 0.21, 0.05, 0.12, 0.31, 0.73, 0.56, 0.17, 0.1, 0.35, 0.8, 0.5, 0.45, 0.3, 0.13, 0.24, 0.59, 0.31, 0.13] : []
  }

  property var livePosition: null
  function verify(tag) {
    function check(ok, reason) {
      if (!ok) console.error("TEST_FAIL: " + tag + " " + reason)
    }
    function bounds(name) {
      const item = root.find(card, name)
      if (!item.visible) return null
      const p = item.mapToItem(card, 0, 0)
      const r = Qt.rect(p.x, p.y, item.width, item.height)
      check(r.x >= -1 && r.y >= -1 && r.right <= card.width + 1 && r.bottom <= card.height + 1,
            name + " outside card " + r)
      return r
    }
    function separated(a, b) {
      return !a || !b || a.right <= b.x || b.right <= a.x || a.bottom <= b.y || b.bottom <= a.y
    }
    const close = bounds("closeAction")
    const primary = bounds("primaryAction")
    const copy = bounds("copyAction")
    const body = bounds("body")
    const notice = bounds("notice")
    const header = bounds("controls")
    const mark = bounds("voiceMark")
    const tagLabel = bounds("languageBadge")
    const meter = bounds("voiceHistory")
    check(card.height <= card.availableHeight, "exceeded height budget")
    check(separated(body, header) && separated(body, notice) && separated(notice, primary), "text overlap")
    check(separated(close, primary) && separated(copy, primary) && separated(close, tagLabel), "action overlap")
    check(separated(mark, meter) && separated(meter, tagLabel), "meter overlap")
    if (card.active) {
      const pos = root.find(card, "closeAction").mapToItem(stage, 0, 0)
      if (!root.livePosition) root.livePosition = pos
      check(pos.x === root.livePosition.x && pos.y === root.livePosition.y, "cancel moved")
      if (card.listening) check(primary.width === primary.height && primary.width >= 32, "stop target")
    }
    const scroll = root.find(card, "textScroll")
    if (body && scroll.contentHeight > scroll.height)
      check(card.failed ? scroll.atYBeginning : scroll.atYEnd, "wrong end of document")
  }

  FloatingWindow {
    implicitWidth: 1280
    implicitHeight: 900
    color: "transparent"
    Rectangle {
      id: stage
      width: 620
      height: 360
      color: "#383639"
      DictationCard {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: bottomGap
        width: Math.min(root.limit, implicitWidth)
        availableHeight: Number(Quickshell.env("CARD_HEIGHT")) || 850
        LayoutMirroring.enabled: I18n.rightToLeft
        LayoutMirroring.childrenInherit: true
      }
    }
  }

  Timer {
    interval: 350
    running: true
    onTriggered: {
      Style.reduceMotion = !!Quickshell.env("REDUCED")
      if (Quickshell.env("BASE_SIZE")) Style.fontBaseSize = Number(Quickshell.env("BASE_SIZE"))
      root.show(0)
      advance.start()
    }
  }
  Timer {
    id: advance
    property int index: 0
    interval: 245
    onTriggered: {
      const tag = root.cases[index][0]
      root.verify(tag)
      const stop = root.find(card, "primaryAction")
      const pos = stop.mapToItem(stage, stop.width / 2, stop.height / 2)
      console.log("GEOMETRY", tag, card.width, card.height, pos.x, pos.y)
      card.grabToImage(result => {
        if (!result.saveToFile(root.output + "/" + tag + ".png")) console.error("TEST_FAIL: " + tag)
        if (++index === root.cases.length) Qt.quit()
        else { root.show(index); advance.restart() }
      })
    }
  }
}
