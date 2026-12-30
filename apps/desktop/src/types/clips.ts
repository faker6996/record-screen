export interface ClipDetails {
  lengthMs: number
  /** Where a copy can start without encoding the video again. */
  keyFramesMs: number[]
  hasAudio: boolean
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
