import type { ReactElement } from 'react'
import { useEffect, useState } from 'react'
import {
  ArrowUpCircle,
  Clock3,
  Keyboard,
  Settings,
  ShieldCheck,
  Video,
} from 'lucide-react'
import { getAppPlatform, getAppSurface } from './surfaces'
import { StageHeader } from '../components/StageHeader'
import {
  CaptureModeSwitch,
  type CaptureMode,
} from '../features/launcher/components/CaptureModeSwitch'
import { HudSurface } from '../features/launcher/components/HudSurface'
import { PermissionsPanel } from '../features/permissions/components/PermissionsPanel'
import { RecorderPanel } from '../features/recorder/components/RecorderPanel'
import { RegionSelectorSurface } from '../features/recorder/components/RegionSelectorSurface'
import { TargetPreviewSurface } from '../features/recorder/components/TargetPreviewSurface'
import { ScreenshotPanel } from '../features/screenshot/components/ScreenshotPanel'
import { ScreenshotSurface } from '../features/screenshot/components/ScreenshotSurface'
import { RecentSessionsPanel } from '../features/library/components/RecentSessionsPanel'
import { SettingsPanel } from '../features/settings/components/SettingsPanel'
import { ShortcutPanel } from '../features/settings/components/ShortcutPanel'
import { WelcomeDialog } from '../features/welcome/components/WelcomeDialog'
import { desktopClient } from '../services/desktop-client'
import { useClipJob } from '../hooks/use-clip-job'
import { useDesktopState } from '../hooks/use-desktop-state'
import { useHudState } from '../hooks/use-hud-state'
import { useUpdateCheck } from '../hooks/use-update-check'
import type { PrintKeyStatus, ShortcutAction } from '../types/desktop'

type LauncherTab =
  | 'recorder'
  | 'recent'
  | 'settings'
  | 'shortcuts'
  | 'permissions'

type ThemeMode = 'dark' | 'light'

const THEME_STORAGE_KEY = 'record-screen:theme-mode'

function readInitialThemeMode(): ThemeMode {
  if (typeof window !== 'undefined') {
    try {
      const saved = window.localStorage.getItem(THEME_STORAGE_KEY)
      if (saved === 'dark' || saved === 'light') {
        return saved
      }
    } catch {
      // Ignore storage access errors in restricted webviews.
    }

    if (window.matchMedia?.('(prefers-color-scheme: light)').matches) {
      return 'light'
    }
  }

  return 'dark'
}

const launcherTabs: Array<{
  id: LauncherTab
  label: string
  icon: ReactElement
  title: string
  description: string
}> = [
  {
    id: 'recorder',
    label: 'Record',
    icon: <Video aria-hidden="true" size={17} strokeWidth={1.8} />,
    title: 'Record',
    description: 'Record the screen or take a screenshot.',
  },
  {
    id: 'recent',
    label: 'Recent',
    icon: <Clock3 aria-hidden="true" size={17} strokeWidth={1.8} />,
    title: 'Recent recordings',
    description: 'Preview, export, or clean up clips saved to disk.',
  },
  {
    id: 'settings',
    label: 'Settings',
    icon: <Settings aria-hidden="true" size={17} strokeWidth={1.8} />,
    title: 'Settings',
    description: 'Configure appearance, output quality, and recording behavior.',
  },
  {
    id: 'shortcuts',
    label: 'Shortcuts',
    icon: <Keyboard aria-hidden="true" size={17} strokeWidth={1.8} />,
    title: 'Global shortcuts',
    description: 'Control recording from anywhere on your desktop.',
  },
  {
    id: 'permissions',
    label: 'Permissions',
    icon: <ShieldCheck aria-hidden="true" size={17} strokeWidth={1.8} />,
    title: 'Permissions',
    description: 'Verify system capture and microphone access.',
  },
]

function LoadingState() {
  return (
    <main className="launcher-shell launcher-shell--message">
      <p className="launcher-shell__message">Loading Record Screen…</p>
    </main>
  )
}

function ErrorState({ message }: { message: string }) {
  return (
    <main className="launcher-shell launcher-shell--message">
      <section className="launcher-shell__message" role="alert">
        <h1 className="stage-header__title">Record Screen could not start</h1>
        <p>{message}</p>
        <p>Close the app and open it again.</p>
      </section>
    </main>
  )
}

function HudLoadingState() {
  return (
    <main className="hud">
      <section className="hud__card">
        <div className="hud__elapsed hud__drag-region" data-tauri-drag-region>
          <span className="hud__dot hud__dot--idle" />
          <strong>00:00:00</strong>
        </div>
      </section>
    </main>
  )
}

function HudApp() {
  const {
    error,
    isLoading,
    pauseResume,
    recorder,
    toggleMicrophone,
    toggleRecording,
  } =
    useHudState()

  if (isLoading) {
    return <HudLoadingState />
  }

  if (!recorder) {
    return (
      <main className="hud">
        <section className="hud__card">
          <div className="hud__elapsed hud__drag-region" data-tauri-drag-region>
            <span className="hud__dot hud__dot--idle" />
            <strong title={error ?? undefined}>HUD unavailable</strong>
          </div>
        </section>
      </main>
    )
  }

  return (
    <HudSurface
      onPauseResume={pauseResume}
      onToggleMicrophone={toggleMicrophone}
      onToggleRecording={toggleRecording}
      recorder={recorder}
    />
  )
}

function RegionSelectorApp() {
  return <RegionSelectorSurface />
}

function TargetPreviewApp() {
  return <TargetPreviewSurface />
}

function LauncherApp() {
  const [activeTab, setActiveTab] = useState<LauncherTab>('recorder')
  const [captureMode, setCaptureMode] = useState<CaptureMode>('record')
  const [themeMode, setThemeMode] = useState<ThemeMode>(readInitialThemeMode)
  const {
    actionError,
    completeWelcome,
    error,
    focusLauncher,
    hideTargetPreview,
    isLoading,
    openPermissionSettings,
    openRecording,
    openReleasePage,
    pauseResume,
    pickOutputDirectory,
    pickScreenshotDirectory,
    refreshPermissions,
    refreshRecentSessions,
    revealRecordingInFolder,
    resetShortcuts,
    requestPermission,
    recorder,
    saveRecordingCopy,
    showCustomRegionPreview,
    trashRecordings,
    showHud,
    showRegionSelector,
    snapshot,
    toggleMicrophone,
    toggleRecording,
    updateAudioInput,
    updateCaptureTarget,
    updateCustomRegion,
    updateLaunchOnLogin,
    updateOutputDirectory,
    updateQualityPreset,
    updateRegionSourceCaptureTarget,
    updateShortcut,
    updateShowHudDuringRecording,
    updateSystemAudioEnabled,
  } = useDesktopState()
  const clipJob = useClipJob()
  const updateCheck = useUpdateCheck(snapshot?.appVersion, snapshot?.platform)
  const [welcomePrintKey, setWelcomePrintKey] = useState<PrintKeyStatus | null>(null)
  const [isWelcomeClosed, setIsWelcomeClosed] = useState(false)
  const isFirstRun = snapshot?.settings.welcomeCompleted === false
  const needsWelcome =
    (isFirstRun || snapshot?.settings.printKeyOffered === false) && !isWelcomeClosed

  useEffect(() => {
    if (!needsWelcome) {
      return
    }
    let isDisposed = false
    desktopClient
      .getPrintKeyStatus()
      .catch((): PrintKeyStatus => ({
        state: 'unused',
        canGiveBack: false,
        asksPermission: false,
        command: '',
      }))
      .then((status) => {
        if (!isDisposed) {
          setWelcomePrintKey(status)
        }
      })
    return () => {
      isDisposed = true
    }
  }, [needsWelcome])

  useEffect(() => {
    document.body.dataset.theme = themeMode
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, themeMode)
    } catch {
      // Ignore storage write errors in restricted webviews.
    }
    return () => {
      delete document.body.dataset.theme
    }
  }, [themeMode])

  useEffect(() => {
    if (activeTab === 'recent') {
      void refreshRecentSessions()
      return
    }

    if (activeTab === 'permissions') {
      void refreshPermissions()
    }
  }, [activeTab, refreshPermissions, refreshRecentSessions])

  useEffect(() => {
    if (!snapshot) {
      return
    }

    if (
      activeTab === 'recorder' &&
      captureMode === 'record' &&
      snapshot.settings.captureTargetId === 'region:custom' &&
      recorder?.status === 'idle'
    ) {
      void showCustomRegionPreview()
      return
    }

    void hideTargetPreview()
  }, [
    activeTab,
    captureMode,
    hideTargetPreview,
    recorder?.status,
    showCustomRegionPreview,
    snapshot,
  ])

  useEffect(() => {
    function handleWindowFocus() {
      if (
        activeTab === 'recorder' &&
        captureMode === 'record' &&
        snapshot?.settings.captureTargetId === 'region:custom' &&
        recorder?.status === 'idle'
      ) {
        void showCustomRegionPreview()
      }
    }

    window.addEventListener('focus', handleWindowFocus)
    return () => {
      window.removeEventListener('focus', handleWindowFocus)
    }
  }, [activeTab, captureMode, recorder?.status, showCustomRegionPreview, snapshot])

  if (error) {
    return <ErrorState message={error} />
  }

  if (isLoading || !snapshot || !recorder) {
    return <LoadingState />
  }

  const currentSnapshot = snapshot
  const currentRecorder = recorder
  const activeTabConfig =
    launcherTabs.find((tab) => tab.id === activeTab) ?? launcherTabs[0]

  const modeSwitch = <CaptureModeSwitch mode={captureMode} onChange={setCaptureMode} />

  function findShortcut(action: ShortcutAction) {
    return (
      currentSnapshot.shortcuts.find(
        (shortcut) => shortcut.action === action && shortcut.enabled,
      ) ?? null
    )
  }

  function renderActiveTab() {
    switch (activeTab) {
      case 'recorder':
        return captureMode === 'screenshot' ? (
          <ScreenshotPanel
            modeSwitch={modeSwitch}
            onEditShortcut={() => {
              setActiveTab('shortcuts')
            }}
            onPickScreenshotDirectory={pickScreenshotDirectory}
            platform={currentSnapshot.platform}
            runtimeError={actionError}
            screenshotDirectory={currentSnapshot.settings.screenshotDirectory}
            shortcut={findShortcut('takeScreenshot')}
          />
        ) : (
          <RecorderPanel
            audioInputs={currentSnapshot.audioInputs}
            captureTargets={currentSnapshot.captureTargets}
            diagnostics={currentSnapshot.diagnostics}
            modeSwitch={modeSwitch}
            onOpenMicrophoneSettings={() => openPermissionSettings('Microphone')}
            onOpenRegionSelector={showRegionSelector}
            onPauseResume={pauseResume}
            onPickOutputDirectory={pickOutputDirectory}
            onToggleMicrophone={toggleMicrophone}
            onToggleRecording={toggleRecording}
            onUpdateAudioInput={updateAudioInput}
            onUpdateCaptureTarget={updateCaptureTarget}
            onUpdateQualityPreset={updateQualityPreset}
            onUpdateRegionSourceCaptureTarget={updateRegionSourceCaptureTarget}
            onUpdateSystemAudioEnabled={updateSystemAudioEnabled}
            platform={currentSnapshot.platform}
            qualityPresets={currentSnapshot.qualityPresets}
            recordShortcut={findShortcut('toggleRecording')}
            recorder={currentRecorder}
            runtimeError={actionError}
            settings={currentSnapshot.settings}
          />
        )
      case 'recent':
        return (
          <RecentSessionsPanel
            clipJob={clipJob}
            onTrashRecordings={trashRecordings}
            onOpenRecording={openRecording}
            onRevealRecordingInFolder={revealRecordingInFolder}
            onSaveRecordingCopy={saveRecordingCopy}
            sessions={currentSnapshot.recentSessions}
          />
        )
      case 'settings':
        return (
          <SettingsPanel
            about={`${currentSnapshot.appName} ${currentSnapshot.appVersion}, ${currentSnapshot.appLicense} license, by ${currentSnapshot.appAuthor}`}
            diagnostics={currentSnapshot.diagnostics}
            checksForUpdates={updateCheck.isEnabled}
            hasSystemAudioSource={currentSnapshot.audioInputs.some((input) => input.kind === 'system')}
            onOpenRegionSelector={showRegionSelector}
            onPickOutputDirectory={pickOutputDirectory}
            onPickScreenshotDirectory={pickScreenshotDirectory}
            onPreviewHud={showHud}
            onUpdateCheckForUpdates={updateCheck.updateEnabled}
            onUpdateThemeMode={setThemeMode}
            onUpdateLaunchOnLogin={updateLaunchOnLogin}
            onUpdateOutputDirectory={updateOutputDirectory}
            onUpdateQualityPreset={updateQualityPreset}
            onUpdateCustomRegion={updateCustomRegion}
            onUpdateShowHudDuringRecording={updateShowHudDuringRecording}
            onUpdateSystemAudioEnabled={updateSystemAudioEnabled}
            qualityPresets={currentSnapshot.qualityPresets}
            settings={currentSnapshot.settings}
            themeMode={themeMode}
          />
        )
      case 'shortcuts':
        return (
          <ShortcutPanel
            onFocusLauncher={focusLauncher}
            onReset={resetShortcuts}
            onUpdateShortcut={updateShortcut}
            platform={currentSnapshot.platform}
            shortcuts={currentSnapshot.shortcuts}
          />
        )
      case 'permissions':
        return (
          <PermissionsPanel
            onOpenPermissionSettings={openPermissionSettings}
            onRefreshPermissions={refreshPermissions}
            onRequestPermission={requestPermission}
            permissions={currentSnapshot.permissions}
          />
        )
    }
  }

  // After an update there is only the Print key left to ask about.
  const isWelcomeOpen =
    needsWelcome &&
    welcomePrintKey !== null &&
    (isFirstRun || welcomePrintKey.state === 'available')

  async function closeWelcome() {
    // Close even when the answer cannot be saved: the app must stay usable.
    setIsWelcomeClosed(true)
    await completeWelcome()
  }

  return (
    <>
      <main inert={isWelcomeOpen} className="launcher-shell">
        <aside className="launcher-sidebar">
          <div className="launcher-sidebar__brand">
            <span aria-hidden="true" className="launcher-sidebar__mark" />
            <strong>{currentSnapshot.appName}</strong>
          </div>

          <nav aria-label="Launcher sections" className="launcher-nav">
            {launcherTabs.map((tab) => (
              <button
                aria-current={activeTab === tab.id ? 'page' : undefined}
                className={`launcher-nav__item ${
                  activeTab === tab.id ? 'launcher-nav__item--active' : ''
                }`}
                key={tab.id}
                onClick={() => {
                  setActiveTab(tab.id)
                }}
                type="button"
              >
                {tab.icon}
                <span>{tab.label}</span>
                {tab.id === 'recorder' && currentRecorder.status !== 'idle' ? (
                  <span
                    aria-label={`Recorder is ${currentRecorder.status}`}
                    className={`launcher-nav__live launcher-nav__live--${currentRecorder.status}`}
                    role="img"
                  />
                ) : null}
              </button>
            ))}
          </nav>

          <div className="launcher-sidebar__footer">
            {updateCheck.newVersion ? (
              <button
                className="launcher-sidebar__update"
                onClick={() => void openReleasePage()}
                title="Opens the download page in your browser"
                type="button"
              >
                <ArrowUpCircle aria-hidden="true" size={17} strokeWidth={1.8} />
                Get version {updateCheck.newVersion}
              </button>
            ) : null}
            <p className="launcher-sidebar__version">v{currentSnapshot.appVersion}</p>
          </div>
        </aside>

        <div className="launcher-stage">
          {activeTab === 'recorder' ? (
            renderActiveTab()
          ) : (
            <div className="stage-page">
              <StageHeader
                description={activeTabConfig.description}
                title={activeTabConfig.title}
              />
              {actionError ? (
                <section className="notice notice--danger" role="alert">
                  <strong>Something went wrong</strong>
                  <p>{actionError}</p>
                </section>
              ) : null}
              {renderActiveTab()}
            </div>
          )}
        </div>
      </main>
      {isWelcomeOpen ? (
        <WelcomeDialog
          launchOnLoginByDefault={isFirstRun || currentSnapshot.settings.launchOnLogin}
          onClose={closeWelcome}
          onUpdateLaunchOnLogin={updateLaunchOnLogin}
          platform={currentSnapshot.platform}
          printKey={welcomePrintKey}
          screenshotShortcut={findShortcut('takeScreenshot')}
        />
      ) : null}
    </>
  )
}

export default function App() {
  const surface = getAppSurface()
  const platform = getAppPlatform()

  useEffect(() => {
    document.body.dataset.surface = surface
    if (platform) {
      document.body.dataset.platform = platform
    }
    return () => {
      delete document.body.dataset.surface
      delete document.body.dataset.platform
    }
  }, [platform, surface])

  if (surface === 'hud') {
    return <HudApp />
  }

  if (surface === 'region-selector') {
    return <RegionSelectorApp />
  }

  if (surface === 'target-preview') {
    return <TargetPreviewApp />
  }

  if (surface === 'screenshot') {
    return <ScreenshotSurface />
  }

  return <LauncherApp />
}
