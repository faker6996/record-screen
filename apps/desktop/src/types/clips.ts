export type ClipFormat = 'mp4' | 'gif'

export interface ClipDetails {
  lengthMs: number
  /** Where a copy can start without encoding the video again. */
  keyFramesMs: number[]
  hasAudio: boolean
  /** What the video can be exported to on this computer. */
  formats: ClipFormat[]
}

export interface SavedClip {
  recordingPath: string
  /** The part of the original that the copy really holds. */
  startMs: number
  endMs: number
}

export interface ClipRange {
  startMs: number
  endMs: number
}

export interface ClipProgress {
  percent: number
  /** Starts at 1. Grows when a result was too large and a smaller one is made. */
  attempt: number
}
