import QtQuick
import qs.Commons

Item {
  id: root
  required property var frame
  required property color accent
  property var history: []
  readonly property double session: frame?.session ?? -1
  readonly property double seq: frame?.seq ?? -1
  onSessionChanged: history = []
  onSeqChanged: {
    if (frame?.state !== "listening") return
    history = frame.preview ? [0.2, 0.42, 0.77, 0.52, 0.23, 0.08, 0.17, 0.38, 0.64, 0.32, 0.15]
                            : history.slice(-31).concat([frame.level])
  }
  readonly property int count: Math.max(1, Math.min(32, Math.floor(width / Math.max(4, Math.min(6, Style.space(5))))))
  Repeater {
    model: root.count
    Rectangle {
      required property int index
      readonly property real sample: root.history[root.history.length - root.count + index] ?? 0
      width: Math.min(Style.space(3), Math.max(1, Math.floor(root.width / root.count * 0.58)))
      x: Math.round(root.width * (index + 0.5) / root.count - width / 2)
      anchors.verticalCenter: parent.verticalCenter
      radius: width / 2
      height: Math.min(root.height, width + (root.height - width) * sample)
      opacity: 0.42 + 0.58 * (index + 1) / root.count
      color: root.accent
      Behavior on height { NumberAnimation { duration: Style.duration(85); easing.type: Easing.OutCubic } }
    }
  }
}
