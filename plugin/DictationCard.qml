import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import qs.Ui

Rectangle {
  id: root

  property var frame: null
  property bool busy: false
  property bool blurAvailable: false
  property bool shown: false
  property real availableHeight: 10000
  readonly property bool frosted: blurAvailable && !Style.reduceMotion
  readonly property string phase: frame?.state ?? "idle"
  readonly property bool listening: phase === "listening"
  readonly property bool active: listening || phase === "starting" || phase === "finalizing"
  readonly property bool done: phase === "completed"
  readonly property bool failed: phase === "error" || phase === "disconnected"
  readonly property string transcript: frame?.text ?? ""
  // The v1 service sends English messages. Preserve unknown diagnostics verbatim.
  function localize(message) {
    if (message === "No speech detected") return strings.t("completed.hint")
    for (const key of ["problem.focus", "problem.mic", "problem.audio", "problem.limit", "problem.paste"])
      if (message && message === strings.englishStrings[key]) return strings.t(key)
    return message
  }
  readonly property string problem: localize(frame?.error ?? "")
  readonly property bool warning: done && !!problem
  readonly property bool hasWords: !active || !!transcript
  readonly property bool empty: done && !transcript
  readonly property bool hasActions: phase === "consent" || phase === "error" || (done && !!transcript)
  readonly property color accent: failed || warning ? Commons.Color.urgent : Commons.Color.accent
  readonly property color ink: Commons.Color.popups.text
  readonly property color surface: Util.alpha(Commons.Color.popups.background, frosted ? 0.94 : 1)
  readonly property int bottomGap: Style.space(28)
  // Fit chrome to the viewport independently of transcript font size.
  function gap(n) { return Math.max(1, Math.min(Style.space(n), Math.round(width * n / 276))) }
  readonly property int inset: gap(18)
  readonly property int target: gap(36)
  readonly property int edge: gap(10)
  readonly property int rowHeight: Math.max(gap(40), header.implicitHeight)
  readonly property int topSpace: active ? (hasWords ? gap(16) : edge) : gap(12)
  readonly property int bottomSpace: active ? edge : gap(16)
  readonly property int extraHeight: topSpace + bottomSpace + rowHeight
    + (hasWords ? gap(9) : 0) + (warning ? notice.height + gap(12) : 0)
    + (hasActions ? actionHeight + gap(16) : 0)
  readonly property int actionHeight: Math.max(target, primary.implicitHeight, copy.implicitHeight)
  signal request(string command)

  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  // Grow upward only. A new word must never move a live action out from
  // under the pointer. The native buttons already handle hover and press.
  implicitWidth: Style.space(432)
  implicitHeight: extraHeight + (hasWords ? body.height : 0)
  radius: gap(18)
  color: surface
  border.width: 1
  border.color: Util.alpha(accent, failed ? 0.58 : 0.38)
  opacity: shown ? 1 : 0

  Rectangle {
    anchors.fill: parent
    anchors.margins: 1
    radius: root.radius - 1
    gradient: Gradient {
      GradientStop { position: 0; color: Util.alpha(root.accent, 0.068) }
      GradientStop { position: 1; color: "transparent" }
    }
  }

  RowLayout {
    id: header
    objectName: "controls"
    anchors.horizontalCenter: parent.horizontalCenter
    y: root.active ? root.height - root.bottomSpace - height : root.topSpace
    width: parent.width - 2 * (root.active ? root.edge : root.gap(13))
    height: root.rowHeight
    spacing: root.gap(6)

    VoiceMark {
      id: mark
      objectName: "voiceMark"
      Layout.preferredWidth: root.gap(40)
      Layout.preferredHeight: Layout.preferredWidth
      accent: root.accent
      phase: root.warning || root.empty ? "error" : root.phase
      shown: root.shown
      level: root.frame?.level ?? 0
    }

    Text {
      objectName: "statusText"
      visible: !root.listening
      Layout.fillWidth: true
      Layout.minimumWidth: 0
      textFormat: Text.PlainText
      text: strings.t(root.warning ? "review" : root.empty ? "empty" : root.phase, "")
      color: root.ink
      font.family: "sans-serif"
      font.pixelSize: Math.min(Style.font.title, root.gap(16))
      font.weight: Font.DemiBold
      wrapMode: Text.Wrap
      maximumLineCount: root.active ? 1 : 2
      elide: Text.ElideRight
    }

    VoiceHistory {
      id: waveform
      objectName: "voiceHistory"
      visible: root.listening
      Layout.fillWidth: true
      Layout.minimumWidth: 0
      Layout.preferredHeight: root.gap(26)
      Layout.leftMargin: root.gap(4)
      Layout.rightMargin: root.gap(4)
      frame: root.frame
      accent: root.accent
    }

    Rectangle {
      id: tag
      visible: !!root.frame?.language && !root.failed && !root.empty && (!root.active || root.listening || !root.tight)
      // Reserve the detected code before it arrives, keeping the meter steady.
      TextMetrics {
        id: detected
        font: badge.font
        text: strings.t("detected").arg("ES")
      }
      implicitWidth: Math.ceil(root.frame?.automatic ? Math.max(badge.implicitWidth, detected.advanceWidth)
                                                     : badge.implicitWidth) + root.gap(16)
      implicitHeight: badge.implicitHeight + root.gap(8)
      Layout.leftMargin: root.gap(4)
      Layout.rightMargin: root.gap(4)
      color: Util.alpha(root.ink, 0.075)
      radius: root.gap(7)
      Text {
        id: badge
        objectName: "languageBadge"
        anchors.centerIn: parent
        textFormat: Text.PlainText
        readonly property string lang: root.frame?.language?.toUpperCase() ?? ""
        text: root.frame?.automatic
          ? (root.frame?.confirmed && lang !== "AUTO" ? strings.t("detected").arg(lang) : strings.t("auto"))
          : lang
        color: root.ink
        font.family: "sans-serif"
        font.pixelSize: Math.min(Style.font.body, root.gap(13))
        font.weight: Font.Medium
      }
    }

    Button {
      id: close
      objectName: "closeAction"
      Layout.preferredWidth: root.target
      Layout.preferredHeight: root.target
      enabled: root.shown && !root.busy
      iconText: "󰅖"
      iconSize: root.gap(16)
      tooltipText: strings.t(root.active ? "cancel" : "dismiss")
      foreground: root.ink
      horizontalPadding: 0
      verticalPadding: 0
      radius: width / 2
      onClicked: root.request(root.active ? "cancel" : "dismiss")
    }

    // Reserve Stop's footprint through startup and finalization. Cancelling
    // stays in the same location throughout a recording.
    Item {
      visible: root.active
      Layout.preferredWidth: root.target
      Layout.preferredHeight: root.target
      Rectangle {
        visible: !root.listening
        anchors.centerIn: parent
        width: root.gap(20)
        height: width
        radius: width / 2
        color: "transparent"
        border.width: root.gap(2)
        border.color: Util.alpha(root.accent, 0.25)
        Rectangle {
          anchors.horizontalCenter: parent.horizontalCenter
          y: -root.gap(1)
          width: root.gap(5)
          height: width
          radius: width / 2
          color: root.accent
        }
        RotationAnimation on rotation {
          from: 0
          to: 360
          duration: Style.duration(800)
          loops: Animation.Infinite
          running: root.shown && root.active && !root.listening && !Style.reduceMotion
        }
      }
    }
  }

  readonly property bool tight: width < Style.space(345)

  TranscriptView {
    id: body
    objectName: "body"
    visible: root.hasWords
    anchors.horizontalCenter: parent.horizontalCenter
    y: root.active ? root.topSpace : header.y + header.height + root.gap(9)
    width: Math.max(1, parent.width - 2 * root.inset)
    maximumHeight: root.availableHeight - root.extraHeight
    maxLines: root.active ? 4 : 7
    session: root.frame?.session ?? -1
    text: root.failed ? (root.problem || strings.t(root.phase + ".hint"))
      : root.transcript || strings.t(root.phase + ".hint", "")
    ink: root.ink
    accent: root.accent
    followEnd: !root.failed
    listening: mark.listening
    amplitude: mark.amplitude
    beat: mark.beat
    pixelSize: root.failed ? Style.font.heading : Math.round(Style.font.display * 0.75)
  }

  Rectangle {
    id: notice
    objectName: "notice"
    visible: root.warning
    anchors.horizontalCenter: parent.horizontalCenter
    y: body.y + body.height + root.gap(12)
    width: body.width
    height: detail.height + root.gap(16)
    radius: root.gap(9)
    color: Util.alpha(root.accent, 0.105)
    TranscriptView {
      id: detail
      anchors.centerIn: parent
      width: Math.max(1, parent.width - 2 * root.gap(12))
      text: root.problem
      session: root.frame?.session ?? -1
      maxLines: 4
      maximumHeight: root.availableHeight * 0.24
      followEnd: false
      pixelSize: Style.font.subtitle
      ink: Util.mix(root.ink, root.accent, 0.24)
      accent: root.accent
    }
  }

  Button {
    id: copy
    objectName: "copyAction"
    visible: root.done && !!root.frame?.canPaste && !!root.transcript
    enabled: root.shown && !root.busy
    anchors.right: primary.left
    anchors.rightMargin: root.gap(8)
    anchors.verticalCenter: primary.verticalCenter
    width: Math.min(implicitWidth, (body.width - root.gap(8)) / 2)
    height: root.actionHeight
    text: strings.t("copy")
    onClicked: root.request("copy")
    foreground: root.ink
    background: Util.alpha(root.ink, 0.085)
    horizontalPadding: root.gap(14)
    verticalPadding: root.gap(6)
    fontFamily: "sans-serif"
    fontSize: Style.font.title
    radius: root.gap(10)
  }

  Button {
    id: primary
    objectName: "primaryAction"
    visible: root.listening || root.hasActions
    enabled: root.shown && !root.busy
    readonly property string action: root.phase === "consent" ? "confirm" : root.listening ? "stop" : !root.done ? "start" : root.frame?.canPaste ? "paste" : "copy"
    anchors.right: parent.right
    anchors.rightMargin: root.active ? root.edge : root.inset
    anchors.bottom: parent.bottom
    anchors.bottomMargin: root.bottomSpace + (root.active ? Math.round((root.rowHeight - height) / 2) : 0)
    width: root.active ? root.target : Math.min(implicitWidth, copy.visible ? (body.width - root.gap(8)) / 2 : body.width)
    height: root.active ? root.target : root.actionHeight
    text: root.active ? "" : strings.t(action)
    tooltipText: root.listening ? strings.t(root.frame?.autoPaste ? "stopPaste" : "stop") : ""
    iconText: root.active ? "" : action === "start" ? "󰑓" : ""
    fontFamily: "sans-serif"
    fontSize: Style.font.title
    horizontalPadding: root.active ? 0 : root.gap(16)
    verticalPadding: root.active ? 0 : root.gap(6)
    radius: root.active ? width / 2 : root.gap(10)
    background: root.active ? Util.alpha(root.accent, 0.21) : Util.alpha(Commons.Color.accent, 0.26)
    foreground: root.ink
    onClicked: root.request(action)
    Rectangle {
      visible: root.listening
      anchors.centerIn: parent
      width: root.gap(12)
      height: width
      radius: root.gap(3)
      color: root.ink
    }
  }
}
