import QtQuick
import qs.Commons

Item {
  id: root
  required property color accent
  required property string phase
  required property bool shown
  required property real level

  readonly property bool listening: phase === "listening" && shown
  readonly property bool working: phase === "starting" || phase === "finalizing"
  readonly property real beat: listening && !Style.reduceMotion ? clock.elapsedTime : 0
  property real amplitude: listening ? level : 0
  Behavior on amplitude { NumberAnimation { duration: Style.duration(120); easing.type: Easing.OutCubic } }

  FrameAnimation {
    id: clock
    running: root.listening && !Style.reduceMotion
    onTriggered: waves.requestPaint()
  }

  Canvas {
    id: waves
    anchors.fill: parent
    visible: clock.running

    // Quadratic arcs join adjacent midpoints. The two contours move in
    // opposite directions, with a much smaller excursion in silence.
    function contour(ctx, n, t, alpha) {
      const size = width / 2
      const a = root.amplitude
      const points = []
      for (let i = 0; i < n; ++i) {
        const angle = 2 * Math.PI * i / n
        const wave = Math.sin(angle * 3 + t * 2) + 0.55 * Math.cos(angle * 5 - t)
        const r = size * (0.706 + 0.14 * a + (0.03 + 0.07 * a) * wave)
        points.push({ x: size + r * Math.cos(angle), y: size + r * Math.sin(angle) })
      }
      ctx.beginPath()
      for (let i = 0; i <= n; ++i) {
        const p = points[i % n], q = points[(i + 1) % n]
        const x = (p.x + q.x) / 2, y = (p.y + q.y) / 2
        if (i === 0) ctx.moveTo(x, y)
        else ctx.quadraticCurveTo(p.x, p.y, x, y)
      }
      ctx.fillStyle = Util.alpha(root.accent, alpha)
      ctx.fill()
    }
    onPaint: {
      const ctx = getContext("2d")
      ctx.clearRect(0, 0, width, height)
      contour(ctx, 11, root.beat * 2.7, 0.34)
      contour(ctx, 12, -root.beat * 1.8 + 1, 0.26)
    }
  }

  Rectangle {
    anchors.centerIn: parent
    width: Math.round(parent.width * 0.59)
    height: width
    radius: width / 2
    color: root.listening ? root.accent : Util.alpha(root.accent, 0.16)
    Text {
      anchors.centerIn: parent
      textFormat: Text.PlainText
      text: root.working ? "󰝲" : root.listening ? "󰍬" : root.phase === "completed" ? "󰄬" : "󰀦"
      color: root.listening ? (Util.luminance(root.accent) > 0.18 ? "black" : "white") : root.accent
      font.family: Style.font.family
      font.pixelSize: Style.font.iconLarge
      RotationAnimation on rotation {
        from: 0
        to: 360
        duration: Style.duration(900)
        loops: Animation.Infinite
        running: root.shown && root.working && !Style.reduceMotion
      }
    }
  }
}
