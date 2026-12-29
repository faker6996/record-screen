/**
 * Errors reach the launcher as plain text. These come from `MICROPHONE_BLOCKED_MESSAGE` in
 * `capture-windows` and `microphone_guidance` in `permissions`.
 */
const BLOCKED_TEXTS = ['blocking the microphone', 'Microphone access is blocked']

export function isMicrophoneBlocked(error: string | null) {
  return error !== null && BLOCKED_TEXTS.some((text) => error.includes(text))
}
