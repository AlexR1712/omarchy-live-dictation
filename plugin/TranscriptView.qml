import QtQuick
import qs.Commons

Item {
  id: root
  required property string text
  required property color ink
  required property color accent
  required property int pixelSize
  required property int maxLines
  required property real maximumHeight
  required property double session
  property bool followEnd: true
  property bool listening: false
  property real beat: 0
  property real amplitude: 0

  // A viewport of complete lines avoids cutting through the top line when
  // scrolled to the end. Keep the last visible line clear of the controls.
  readonly property real line: words.contentHeight / Math.max(1, words.lineCount)
  readonly property int lines: Math.max(1, Math.min(maxLines, Math.floor(maximumHeight / Math.max(1, line))))
  implicitHeight: Math.min(words.contentHeight, Math.ceil(line * lines))
  LayoutMirroring.enabled: false
  LayoutMirroring.childrenInherit: true

  Flickable {
    id: scroll
    objectName: "textScroll"
    anchors.fill: parent
    clip: true
    contentHeight: words.contentHeight
    contentWidth: width
    boundsBehavior: Flickable.StopAtBounds
    property bool following: root.followEnd
    function follow() {
      if (root.followEnd && following && !moving) contentY = Math.max(0, contentHeight - height)
    }
    onMovementStarted: following = false
    onMovementEnded: following = atYEnd
    onAtYEndChanged: if (atYEnd && !moving) following = true
    onContentHeightChanged: Qt.callLater(follow)
    onHeightChanged: Qt.callLater(follow)
    Connections {
      function onFollowEndChanged() {
        scroll.following = root.followEnd
        scroll.contentY = 0
        Qt.callLater(scroll.follow)
      }
      target: root
      function onSessionChanged() {
        scroll.following = root.followEnd
        scroll.contentY = 0
        Qt.callLater(scroll.follow)
      }
    }

    TextEdit {
      id: words
      objectName: "transcript"
      enabled: false
      readOnly: true
      textFormat: TextEdit.PlainText
      wrapMode: TextEdit.Wrap
      cursorPosition: length
      readonly property bool rtl: isRightToLeft(0, length)
      readonly property int room: root.listening ? Style.space(22) : 0
      x: rtl ? room : 0
      width: Math.max(1, parent.width - room)
      height: contentHeight
      font.family: "sans-serif"
      font.pixelSize: root.pixelSize
      text: root.text
      color: root.ink

      Row {
        id: pulse
        objectName: "voiceCursor"
        visible: root.listening
        readonly property rect end: words.cursorRectangle
        // A bidirectional cursor can sit inside the last run of glyphs.
        // In that case place the meter in its own trailing gutter.
        readonly property bool mixed: /[\u0590-\u08ff]/.test(words.text) && /[A-Za-zÀ-ž]/.test(words.text)
        readonly property int gap: Style.space(6)
        x: words.rtl ? (mixed ? 0 : end.x) - width - gap : (mixed ? words.width : end.x) + gap
        y: end.y + (end.height - height) / 2
        height: end.height
        spacing: Style.space(2)
        Repeater {
          model: 3
          Rectangle {
            required property int index
            anchors.verticalCenter: parent.verticalCenter
            width: Style.space(3)
            radius: width / 2
            color: root.accent
            height: Math.round(pulse.height * (0.18 + (index === 1 ? 0.14 : 0) + root.amplitude * 0.54
              * (0.5 + 0.5 * Math.sin(root.beat * 6 + index * 1.4))))
          }
        }
      }
    }
  }

  Rectangle {
    visible: scroll.contentHeight > scroll.height
    anchors.right: parent.right
    anchors.rightMargin: -Math.min(Style.space(8), root.width * 0.025)
    width: Math.max(2, Style.space(2))
    height: Math.max(Style.space(12), scroll.visibleArea.heightRatio * root.height)
    y: (root.height - height) * scroll.contentY / Math.max(1, scroll.contentHeight - root.height)
    radius: width / 2
    color: Util.alpha(root.ink, 0.32)
  }
}
