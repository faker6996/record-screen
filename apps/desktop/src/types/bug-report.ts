export interface BugReportDraft {
  title: string
  steps: string[]
  expected: string
  actual: string
  /** The program that has the bug, and its version. */
  app: string
  os: string
  display: string
}

export interface BugReportForm {
  draft: BugReportDraft
  /** Null for recordings made before these details were kept. */
  recorded: 'desktop' | 'window' | 'region' | null
  recorderVersion: string | null
}
