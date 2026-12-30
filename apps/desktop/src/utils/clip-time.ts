/** `1:04.3`, or `1:02:04.3` from one hour on. Rounded down, like a player shows it. */
export function formatClipTime(milliseconds: number) {
  const tenths = Math.floor(milliseconds / 100)
  const seconds = Math.floor(tenths / 10)
  const minutes = Math.floor(seconds / 60)
  const hours = Math.floor(minutes / 60)
  const rest = `${String(seconds % 60).padStart(2, '0')}.${tenths % 10}`
  return hours > 0
    ? `${hours}:${String(minutes % 60).padStart(2, '0')}:${rest}`
    : `${minutes}:${rest}`
}

/** The key frame at or before `startMs`: where a copy without encoding starts. */
export function keyFrameBefore(keyFramesMs: number[], startMs: number) {
  return keyFramesMs.filter((time) => time <= startMs).at(-1) ?? keyFramesMs[0] ?? 0
}
