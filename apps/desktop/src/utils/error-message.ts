/** Tauri commands reject with plain strings, so `instanceof Error` alone hides the reason. */
export function errorMessage(reason: unknown, fallback: string) {
  if (typeof reason === 'string' && reason.trim()) {
    return reason
  }

  return reason instanceof Error && reason.message ? reason.message : fallback
}
