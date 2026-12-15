// Frames are complete replacements, including the initial snapshot after a reconnect.
function parse(line, session, seq) {
  if (!line || line.length > 262144) return null
  var frame
  try { frame = JSON.parse(line) } catch (_) { return null }
  if (!frame || frame.v !== 1 ||
      !Number.isSafeInteger(frame.session) || frame.session < 0 ||
      !Number.isSafeInteger(frame.seq) || frame.seq < 0 ||
      frame.session < session || (frame.session === session && frame.seq <= seq) ||
      ["idle", "consent", "starting", "listening", "finalizing", "completed", "cancelled", "error"].indexOf(frame.state) < 0 ||
      typeof frame.text !== "string" || frame.text.length > 65536)
    return null

  return {
    session: frame.session,
    seq: frame.seq,
    state: frame.state,
    text: frame.text,
    automatic: frame.mode === "auto" || frame.language === "auto" || frame.confirmed !== true,
    autoPaste: frame.auto_paste === true,
    language: ["auto", "es", "en", "it", "pt"].indexOf(frame.language) >= 0 ? frame.language : "",
    confirmed: frame.confirmed === true,
    level: frame.state === "listening" && Number.isFinite(frame.level) ? Math.max(0, Math.min(frame.level, 1)) : 0,
    error: typeof frame.error === "string" ? frame.error.slice(0, 512) : "",
    canPaste: frame.can_paste === true && frame.state === "completed"
  }
}
