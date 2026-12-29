import { desktopClient } from './desktop-client'

const STORAGE_KEY = 'record-screen:update-check'
const CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000

interface UpdateCheckState {
  isEnabled: boolean
  checkedAt: number
  latestVersion: string | null
}

const DEFAULT_STATE: UpdateCheckState = { isEnabled: true, checkedAt: 0, latestVersion: null }

function loadState(): UpdateCheckState {
  try {
    const saved = JSON.parse(
      window.localStorage.getItem(STORAGE_KEY) ?? '{}',
    ) as Partial<UpdateCheckState>
    return {
      isEnabled: saved.isEnabled !== false,
      checkedAt: typeof saved.checkedAt === 'number' ? saved.checkedAt : 0,
      latestVersion: typeof saved.latestVersion === 'string' ? saved.latestVersion : null,
    }
  } catch {
    // Unreadable or no access to storage in a restricted webview.
    return DEFAULT_STATE
  }
}

function saveState(state: UpdateCheckState) {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
  } catch {
    // Ignore storage write errors in restricted webviews.
  }
}

export function isUpdateCheckEnabled() {
  return loadState().isEnabled
}

export function setUpdateCheckEnabled(isEnabled: boolean) {
  saveState({ ...loadState(), isEnabled })
}

function isNewer(candidate: string, current: string) {
  const candidateParts = candidate.split('.').map(Number)
  const currentParts = current.split('.').map(Number)
  for (let index = 0; index < 3; index += 1) {
    const difference = (candidateParts[index] ?? 0) - (currentParts[index] ?? 0)
    if (difference !== 0) {
      return difference > 0
    }
  }
  return false
}

/** The version to update to, or `null`. Asks GitHub at most once a day. */
export async function findUpdate(currentVersion: string, platform: string) {
  const state = loadState()
  if (!state.isEnabled) {
    return null
  }

  let latestVersion = state.latestVersion
  const age = Date.now() - state.checkedAt
  if (age < 0 || age >= CHECK_INTERVAL_MS) {
    latestVersion = await desktopClient.getLatestVersion(platform)
    // The setting may have changed while GitHub was answering.
    saveState({ ...loadState(), checkedAt: Date.now(), latestVersion })
  }
  return latestVersion && isNewer(latestVersion, currentVersion) ? latestVersion : null
}
