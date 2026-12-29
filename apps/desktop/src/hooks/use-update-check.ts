import { useEffect, useState } from 'react'
import {
  findUpdate,
  isUpdateCheckEnabled,
  setUpdateCheckEnabled,
} from '../services/update-check'

export function useUpdateCheck(currentVersion: string | undefined, platform: string | undefined) {
  const [isEnabled, setIsEnabled] = useState(isUpdateCheckEnabled)
  const [foundVersion, setFoundVersion] = useState<string | null>(null)

  useEffect(() => {
    if (!isEnabled || !currentVersion || !platform) {
      return
    }
    let isDisposed = false
    findUpdate(currentVersion, platform)
      .then((version) => {
        if (!isDisposed) {
          setFoundVersion(version)
        }
      })
      // Offline, or GitHub is unavailable. The next opening tries again.
      .catch(() => undefined)
    return () => {
      isDisposed = true
    }
  }, [currentVersion, isEnabled, platform])

  function updateEnabled(nextEnabled: boolean) {
    setUpdateCheckEnabled(nextEnabled)
    setIsEnabled(nextEnabled)
  }

  return { isEnabled, newVersion: isEnabled ? foundVersion : null, updateEnabled }
}
