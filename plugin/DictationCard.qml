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
  readonly property bool frosted: blurAvailable && !Style.reduceMotion
  property bool shown: false
  readonly property string phase: frame?.state ?? "idle"
  readonly property bool listening: phase === "listening"
  readonly property bool active: listening || phase === "starting" || phase === "finalizing"
  readonly property bool done: phase === "completed"
  readonly property bool failed: phase === "error" || phase === "disconnected"
  readonly property string transcript: frame?.text ?? ""
  readonly property string problem: frame?.error ?? ""
  readonly property color accent: failed ? Commons.Color.urgent : Commons.Color.accent
  readonly property color ink: Commons.Color.popups.text
  readonly property color surface: Util.alpha(Commons.Color.popups.background, frosted ? 0.86 : 1)
  readonly property bool hasWords: !active || transcript.length > 0
  readonly property int bottomGap: Style.space(40)
  readonly property int paddingX: Style.space(active ? 14 : 22)
  readonly property bool narrow: width < Style.space(active ? 280 : 465)
  signal request(string command)

  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  implicitWidth: Style.space(active ? (hasWords ? 436 : 308) : 554)
  Behavior on implicitWidth { NumberAnimation { duration: Style.duration(165); easing.type: Easing.OutCubic } }
  implicitHeight: content.implicitHeight + Style.space(active ? (hasWords ? 18 : 10) : 24)
  radius: active ? Math.min(height / 2, Style.space(26)) : Style.cornerRadius
  color: surface
  border.width: 1
  border.color: Util.alpha(accent, 0.55)

  Rectangle {
    anchors.fill: parent
    anchors.margins: 1
    radius: root.radius
    gradient: Gradient {
      GradientStop { position: 0; color: Util.alpha(root.accent, 0.095) }
      GradientStop { position: 1; color: "transparent" }
    }
  }

  opacity: shown ? 1 : 0
  scale: shown ? 1 : 0.97
  transformOrigin: Item.Bottom
  Behavior on opacity { NumberAnimation { duration: Style.duration(root.shown ? 180 : 120); easing.type: Easing.OutCubic } }
  Behavior on scale { NumberAnimation { duration: Style.duration(180); easing.type: Easing.Bezier; easing.bezierCurve: Style.easeOut } }

  Column {
    id: content
    anchors.horizontalCenter: parent.horizontalCenter
    y: Style.space(root.active ? (root.hasWords ? 13 : 5) : 16)
    width: Math.max(1, root.width - 2 * root.paddingX)
    spacing: Style.space(root.active ? 5 : 10)

    Item {
      visible: root.hasWords
      anchors.horizontalCenter: parent.horizontalCenter
      width: parent.width - (root.active ? Style.space(14) : 0)
      height: Math.min(Style.space(root.active ? 84 : 168), scroll.contentHeight)
      Behavior on height { NumberAnimation { duration: Style.duration(140); easing.type: Easing.OutCubic } }

      Flickable {
        id: scroll
        anchors.fill: parent
        clip: true
        contentHeight: words.height
        contentWidth: width
        boundsBehavior: Flickable.StopAtBounds
        property bool following: true
        property double session: root.frame?.session ?? -1
        function follow() {
          if (following && !moving) contentY = Math.max(0, contentHeight - height)
        }
        onMovementStarted: following = false
        onMovementEnded: following = atYEnd
        onAtYEndChanged: if (atYEnd && !moving) following = true
        onContentHeightChanged: Qt.callLater(follow)
        onHeightChanged: Qt.callLater(follow)
        onSessionChanged: {
          following = true
          Qt.callLater(follow)
        }

        // A read-only plain document gives an exact end-of-line rectangle
        // after wrapping, without ever interpreting text as HTML.
        TextEdit {
          id: words
          objectName: "transcript"
          enabled: false
          readOnly: true
          textFormat: TextEdit.PlainText
          wrapMode: TextEdit.Wrap
          LayoutMirroring.enabled: false
          cursorPosition: length
          readonly property bool rtl: isRightToLeft(0, length)
          x: rtl ? Style.space(25) : 0
          width: Math.max(1, parent.width - Style.space(25))
          height: contentHeight
          font.family: "sans-serif"
          font.pixelSize: Math.round(Style.font.display * (root.active ? 0.74 : 0.86))
          text: root.failed ? (root.problem || strings.t(root.phase + ".hint"))
            : root.transcript || strings.t(root.phase + ".hint", "")
          color: root.ink
          opacity: root.done || root.failed ? 1 : root.transcript ? 0.93 : 0.72
          Behavior on opacity { NumberAnimation { duration: Style.duration(150) } }

          Row {
            readonly property rect end: words.cursorRectangle
            x: words.rtl ? end.x - width - Style.space(6) : end.x + Style.space(6)
            y: end.y + (end.height - height) / 2
            height: Style.space(22)
            spacing: Style.space(2)
            scale: mark.listening ? 1 : 0
            Behavior on scale { NumberAnimation { duration: Style.duration(115); easing.type: Easing.OutCubic } }
            Repeater {
              model: 3
              Rectangle {
                required property int index
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(2, Style.space(3))
                radius: width / 2
                color: root.accent
                height: Style.space(4 + (index === 1 ? 3 : 0) + (2 + mark.amplitude * 13)
                  * (0.5 + 0.5 * Math.sin(mark.beat * 6 + index * 1.4)))
              }
            }
          }
        }
      }

      Repeater {
        model: 2
        Rectangle {
          required property int index
          visible: index === 0 ? !scroll.atYBeginning : !scroll.atYEnd
          y: index === 0 ? 0 : parent.height - height
          rotation: index * 180
          width: parent.width
          height: Style.space(14)
          gradient: Gradient {
            GradientStop { position: 0; color: root.surface }
            GradientStop { position: 1; color: "transparent" }
          }
        }
      }
    }

    Text {
      visible: root.done && root.problem !== ""
      width: parent.width
      text: root.problem
      textFormat: Text.PlainText
      wrapMode: Text.Wrap
      maximumLineCount: 3
      elide: Text.ElideRight
      font.family: Style.font.family
      font.pixelSize: Style.font.body
      color: root.ink
    }

    Rectangle { visible: !root.active; width: parent.width; height: 1; color: Util.alpha(root.ink, 0.12) }

    GridLayout {
      width: parent.width
      columns: root.narrow ? 1 : 2
      columnSpacing: Style.space(8)
      rowSpacing: Style.space(4)
      RowLayout {
        Layout.fillWidth: true
        spacing: Style.space(9)
        VoiceMark {
          id: mark
          Layout.preferredWidth: Style.space(root.active ? 42 : 50)
          Layout.preferredHeight: Layout.preferredWidth
          Layout.leftMargin: -Style.space(root.active ? 6 : 10)
          accent: root.accent
          phase: root.phase
          shown: root.shown
          level: root.frame?.level ?? 0
        }
        Text {
          visible: !root.listening
          Layout.minimumWidth: Math.min(implicitWidth, Math.max(1, parent.width - Style.space(120)))
          Layout.maximumWidth: implicitWidth
          textFormat: Text.PlainText
          text: strings.t(root.phase, "")
          color: root.ink
          font.family: Style.font.family
          font.pixelSize: Style.font.subtitle
          font.bold: true
          elide: Text.ElideRight
        }
        Row {
          id: waveform
          objectName: "voiceHistory"
          visible: root.listening && root.shown
          spacing: Style.space(2)
          height: Style.space(26)
          property var history: []
          property double session: root.frame?.session ?? -1
          property double seq: root.frame?.seq ?? -1
          onSessionChanged: history = []
          onSeqChanged: {
            if (!root.listening) return
            history = history.slice(-16).concat([root.frame.level])
          }
          Repeater {
            model: 17
            Rectangle {
              required property int index
              width: Math.max(2, Style.space(3))
              radius: width / 2
              anchors.verticalCenter: parent.verticalCenter
              readonly property real sample: waveform.history[waveform.history.length - 17 + index] ?? 0
              height: Style.space(3 + 21 * sample)
              opacity: 0.4 + 0.6 * (index / 16)
              color: root.accent
              Behavior on height { NumberAnimation { duration: Style.duration(85); easing.type: Easing.OutCubic } }
            }
          }
        }
        Rectangle {
          visible: !!root.frame?.language && !root.failed
          implicitWidth: badge.implicitWidth + Style.space(14)
          implicitHeight: badge.implicitHeight + Style.space(6)
          color: Util.alpha(root.accent, 0.13)
          radius: Math.min(Style.cornerRadius, Style.space(4))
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
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
          }
        }
        Item { Layout.fillWidth: true }
      }

      RowLayout {
        Layout.alignment: Qt.AlignRight
        Layout.maximumWidth: implicitWidth
        Layout.minimumWidth: Math.min(parent.width, implicitWidth)
        spacing: Style.space(7)
        enabled: root.shown && !root.busy
        Button {
          objectName: "closeAction"
          text: root.active ? "" : strings.t("dismiss")
          iconText: root.active ? "󰅖" : ""
          tooltipText: root.active ? strings.t("cancel") : ""
          horizontalPadding: Style.space(8)
          onClicked: root.request(root.active ? "cancel" : "dismiss")
        }
        Button {
          visible: root.done && !!root.frame?.canPaste && root.transcript.length > 0
          text: strings.t("copy")
          bordered: true
          onClicked: root.request("copy")
        }
        Button {
          objectName: "primaryAction"
          visible: root.listening || root.phase === "error" || (root.done && root.transcript.length > 0)
          readonly property string action: root.listening ? "stop" : !root.done ? "start" : root.frame?.canPaste ? "paste" : "copy"
          text: action === "stop" ? "" : strings.t(action)
          tooltipText: action === "stop" ? strings.t(root.frame?.autoPaste ? "stopPaste" : "stop") : ""
          iconText: action === "stop" ? "󰓛" : action === "start" ? "󰑓" : action === "copy" ? "󰆏" : ""
          fontSize: Style.font.subtitle
          horizontalPadding: Style.space(root.active ? 9 : 14)
          verticalPadding: Style.space(8)
          radius: root.active ? Math.min(width, height) / 2 : Style.cornerRadius
          background: Util.alpha(Commons.Color.accent, 0.22)
          foreground: root.ink
          onClicked: root.request(action)
        }
      }
    }
  }
}
