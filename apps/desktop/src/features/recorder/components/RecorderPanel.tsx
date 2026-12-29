import { LoaderCircle, Pause, Play } from 'lucide-react'
import type { ReactNode } from 'react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Accelerator } from '../../../components/Accelerator'
import { Combobox } from '../../../components/Combobox'
import { StageHeader } from '../../../components/StageHeader'
import { Switch } from '../../../components/Switch'
import { useMicCheck } from '../../../hooks/use-mic-check'
import type {
  AppSettings,
  AudioInputOption,
  CaptureTargetOption,
  RecorderSnapshot,
  RuntimeDiagnostics,
  ShortcutBinding,
} from '../../../types/desktop'
import { isMicrophoneBlocked } from '../../../utils/microphone-access'
import { SourceTiles, type SourceKind, type SourceTile } from './SourceTiles'

const FULL_DESKTOP_TARGET_ID = 'full-desktop'
const CUSTOM_REGION_TARGET_ID = 'region:custom'
const WINDOW_TARGET_PREFIX = 'window:'

interface RecorderPanelProps {
  audioInputs: AudioInputOption[]
  captureTargets: CaptureTargetOption[]
  diagnostics: RuntimeDiagnostics
  modeSwitch: ReactNode
  onOpenMicrophoneSettings: () => Promise<void>
  onOpenRegionSelector: () => Promise<void>
  onPauseResume: () => Promise<void>
  onPickOutputDirectory: () => Promise<void>
  onToggleMicrophone: () => Promise<void>
  onToggleRecording: () => Promise<void>
  onUpdateAudioInput: (audioInputId: string) => Promise<void>
  onUpdateCaptureTarget: (captureTargetId: string) => Promise<void>
  onUpdateQualityPreset: (qualityPreset: string) => Promise<void>
  onUpdateRegionSourceCaptureTarget: (
    regionSourceCaptureTargetId: string,
  ) => Promise<void>
  onUpdateSystemAudioEnabled: (enabled: boolean) => Promise<void>
  platform: string
  qualityPresets: string[]
  recordShortcut: ShortcutBinding | null
  recorder: RecorderSnapshot
  runtimeError: string | null
  settings: AppSettings
}

function sourceKindOf(captureTargetId: string): SourceKind {
  if (captureTargetId === CUSTOM_REGION_TARGET_ID) {
    return 'region'
  }

  return captureTargetId.startsWith(WINDOW_TARGET_PREFIX) ? 'window' : 'desktop'
}

function qualityPresetLabel(preset: string) {
  return preset.replace(' / ', ' · ')
}

/** Keeps a selection visible after its window or device has gone away. */
function withSelected(
  options: Array<{ value: string; label: string }>,
  selectedId: string,
  missingLabel: string,
) {
  return options.some((option) => option.value === selectedId)
    ? options
    : [{ value: selectedId, label: missingLabel }, ...options]
}

function parseElapsedSeconds(label: string, status: RecorderSnapshot['status']) {
  if (status === 'idle') {
    return 0
  }

  const normalized = label.replace(/^(Paused at|Finalizing)\s+/i, '').trim()
  const parts = normalized
    .split(':')
    .map((part) => Number.parseInt(part, 10))
    .filter((part) => Number.isFinite(part))

  if (parts.length === 3) {
    return parts[0] * 3600 + parts[1] * 60 + parts[2]
  }

  if (parts.length === 2) {
    return parts[0] * 60 + parts[1]
  }

  return 0
}

function formatElapsed(totalSeconds: number) {
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  const seconds = totalSeconds % 60

  return [hours, minutes, seconds]
    .map((value) => value.toString().padStart(2, '0'))
    .join(':')
}

function RecorderElapsed({
  label,
  status,
}: {
  label: string
  status: RecorderSnapshot['status']
}) {
  const [displayElapsedSeconds, setDisplayElapsedSeconds] = useState(() =>
    parseElapsedSeconds(label, status),
  )

  useEffect(() => {
    setDisplayElapsedSeconds(parseElapsedSeconds(label, status))
  }, [label, status])

  useEffect(() => {
    if (status !== 'recording') {
      return
    }

    const timer = window.setInterval(() => {
      setDisplayElapsedSeconds((current) => current + 1)
    }, 1000)

    return () => {
      window.clearInterval(timer)
    }
  }, [status])

  return <>{formatElapsed(displayElapsedSeconds)}</>
}

export function RecorderPanel({
  audioInputs,
  captureTargets,
  diagnostics,
  modeSwitch,
  onOpenMicrophoneSettings,
  onOpenRegionSelector,
  onPauseResume,
  onPickOutputDirectory,
  onToggleMicrophone,
  onToggleRecording,
  onUpdateAudioInput,
  onUpdateCaptureTarget,
  onUpdateQualityPreset,
  onUpdateRegionSourceCaptureTarget,
  onUpdateSystemAudioEnabled,
  platform,
  qualityPresets,
  recordShortcut,
  recorder,
  runtimeError,
  settings,
}: RecorderPanelProps) {
  const {
    active: micCheckActive,
    error: micCheckError,
    hasSignal,
    level: micLevel,
    supported: micCheckSupported,
    toggle: toggleMicCheck,
    stop: stopMicCheck,
  } = useMicCheck()
  const lastTargetIds = useRef<Partial<Record<SourceKind, string>>>({})

  const isPreparing =
    recorder.status === 'recording' &&
    !recorder.canPause &&
    recorder.activeEncoderLabel === null &&
    recorder.pauseNote?.includes('preparing the native capture session') === true
  const isIdle = recorder.status === 'idle'
  const isPaused = recorder.status === 'paused'
  const isFinalizing = recorder.status === 'finalizing'
  const pauseDisabled = !recorder.canPause || isFinalizing
  const visualState = isPreparing ? 'starting' : recorder.status

  const selectedTargetId = settings.captureTargetId
  const sourceKind = sourceKindOf(selectedTargetId)
  const targetsByKind = useMemo(() => {
    const groups: Record<SourceKind, Array<{ value: string; label: string }>> = {
      desktop: [],
      window: [],
      region: [],
    }
    for (const target of captureTargets) {
      groups[sourceKindOf(target.id)].push({
        value: target.id,
        label: target.label.replace(/^Window\s+·\s+/, ''),
      })
    }
    return groups
  }, [captureTargets])
  const displayCount = targetsByKind.desktop.filter(
    (target) => target.value !== FULL_DESKTOP_TARGET_ID,
  ).length
  const windowCount = targetsByKind.window.length
  const regionSupported =
    diagnostics.supportsCustomRegion && targetsByKind.region.length > 0
  const tiles: SourceTile[] = [
    {
      kind: 'desktop',
      label: 'Desktop',
      detail: displayCount > 1 ? `${displayCount} displays` : 'Entire screen',
      disabled: false,
    },
    {
      kind: 'window',
      label: 'Window',
      detail: windowCount > 0 ? `${windowCount} open` : 'None available',
      disabled: windowCount === 0 && sourceKind !== 'window',
    },
    {
      kind: 'region',
      label: 'Region',
      detail: regionSupported
        ? `${settings.regionWidth} × ${settings.regionHeight}`
        : 'Not supported here',
      disabled: !regionSupported,
    },
  ]
  // Where a region is drawn on one screen, neither windows nor the entire desktop fit here.
  const regionDisplayOptions = useMemo(
    () =>
      captureTargets
        .filter(
          (target) =>
            target.id !== FULL_DESKTOP_TARGET_ID && sourceKindOf(target.id) === 'desktop',
        )
        .map((target) => ({ value: target.id, label: target.label })),
    [captureTargets],
  )
  const regionDisplayId =
    regionDisplayOptions.find(
      (target) => target.value === settings.regionSourceCaptureTargetId,
    )?.value ??
    regionDisplayOptions[0]?.value ??
    settings.regionSourceCaptureTargetId

  const selectedAudioInput =
    audioInputs.find((input) => input.id === settings.audioInputId) ?? null
  const microphoneOptions = useMemo(
    () =>
      audioInputs
        .filter((input) => input.kind !== 'system')
        .map((input) => ({ value: input.id, label: input.label })),
    [audioInputs],
  )
  const systemInputSelected = selectedAudioInput?.kind === 'system'
  const micEnumerationUnavailable =
    selectedAudioInput?.id === 'default' &&
    audioInputs.length === 1 &&
    selectedAudioInput.description
      .toLowerCase()
      .includes('could not enumerate directshow microphone devices')
  const micCheckDisabled =
    !recorder.micEnabled ||
    !micCheckSupported ||
    !isIdle ||
    micEnumerationUnavailable ||
    systemInputSelected
  const micLevelPercent = recorder.micEnabled ? Math.round(micLevel * 100) : 0
  const micStatus = !recorder.micEnabled
    ? 'Audio off'
    : micEnumerationUnavailable
      ? 'No mic detected'
      : micCheckError
        ? 'Test failed'
        : micCheckActive
          ? hasSignal
            ? `Mic detected, ${micLevelPercent}%`
            : 'Listening…'
          : null
  const systemAudioSupported =
    diagnostics.supportsSystemAudio &&
    audioInputs.some((input) => input.kind === 'system')

  const activePath = recorder.activeOutputPath ?? recorder.outputDirectory
  const filenameStart =
    Math.max(activePath.lastIndexOf('/'), activePath.lastIndexOf('\\')) + 1

  const title = isIdle
    ? 'Ready to Record'
    : isPreparing
      ? 'Preparing Recorder'
      : isPaused
        ? 'Paused'
        : isFinalizing
          ? 'Finalizing'
          : 'Recording'
  const description = isIdle
    ? 'Choose what to capture, then start.'
    : isPreparing
      ? 'Starting the capture session. You can stop now if you changed your mind.'
      : isPaused
        ? 'Capture is paused. Resume when you are ready.'
        : isFinalizing
          ? 'Writing the recording file. Wait a moment before starting another one.'
          : 'Everything below is locked until you stop.'

  useEffect(() => {
    if ((!isIdle || !recorder.micEnabled) && micCheckActive) {
      void stopMicCheck()
    }
  }, [isIdle, micCheckActive, recorder.micEnabled, stopMicCheck])

  function selectSource(kind: SourceKind) {
    lastTargetIds.current[sourceKind] = selectedTargetId

    if (kind === 'region') {
      void onOpenRegionSelector()
      return
    }

    if (kind === sourceKind) {
      return
    }

    const options = targetsByKind[kind]
    const nextTarget =
      options.find((option) => option.value === lastTargetIds.current[kind]) ?? options[0]
    if (nextTarget) {
      void onUpdateCaptureTarget(nextTarget.value)
    }
  }

  async function recordWithoutMicrophone() {
    await onToggleMicrophone()
    await onToggleRecording()
  }

  return (
    <section aria-label="Recorder controls" className="stage-page recorder-panel">
      <StageHeader
        aside={modeSwitch}
        badge={
          <span
            className={`status-pill status-pill--${visualState}`}
            data-testid="recorder-status-pill"
          >
            {visualState}
          </span>
        }
        description={description}
        title={title}
      />

      {isIdle && recorder.micEnabled && isMicrophoneBlocked(runtimeError ?? micCheckError) ? (
        <section className="notice notice--danger" role="alert">
          <strong>The microphone is blocked</strong>
          <p>
            Your system does not let desktop apps use it. Allow it in the system settings, or
            record without your voice.
          </p>
          <div className="notice__actions">
            <button
              className="button button--emphasis button--small"
              onClick={() => void onOpenMicrophoneSettings()}
              type="button"
            >
              Open microphone settings
            </button>
            <button
              className="button button--secondary button--small"
              onClick={() => void recordWithoutMicrophone()}
              type="button"
            >
              Turn off microphone and record
            </button>
          </div>
        </section>
      ) : runtimeError ? (
        <section className="notice notice--danger" role="alert">
          <strong>Recorder issue</strong>
          <p>{runtimeError}</p>
        </section>
      ) : null}

      {isIdle ? (
        <>
          <SourceTiles activeKind={sourceKind} onSelect={selectSource} tiles={tiles} />

          <div className="row-list">
            {sourceKind === 'region' ? (
              <div className="row">
                <div className="row__copy">
                  <strong>Region</strong>
                  <span className="row__note">
                    At {settings.regionX}, {settings.regionY}
                  </span>
                </div>
                <div className="row__control">
                  {diagnostics.regionSpansDisplays ? null : (
                    <Combobox
                      ariaLabel="Custom region source display"
                      className="row__combobox"
                      onChange={(targetId) => {
                        void onUpdateRegionSourceCaptureTarget(targetId)
                      }}
                      options={regionDisplayOptions}
                      value={regionDisplayId}
                    />
                  )}
                  <button
                    className="button button--secondary"
                    onClick={() => void onOpenRegionSelector()}
                    type="button"
                  >
                    Edit on screen
                  </button>
                </div>
              </div>
            ) : (
              <div className="row">
                <div className="row__copy">
                  <strong>{sourceKind === 'window' ? 'Window' : 'Screen'}</strong>
                </div>
                <div className="row__control">
                  <Combobox
                    ariaLabel="Capture target"
                    className="row__combobox"
                    onChange={(targetId) => {
                      void onUpdateCaptureTarget(targetId)
                    }}
                    options={withSelected(
                      targetsByKind[sourceKind],
                      selectedTargetId,
                      sourceKind === 'window' ? 'Window was closed' : 'Display not found',
                    )}
                    triggerTestId="recorder-capture-target-trigger"
                    value={selectedTargetId}
                  />
                </div>
              </div>
            )}

            <div className="row">
              <div className="row__copy">
                <strong>Microphone</strong>
                {micStatus ? (
                  <span aria-live="polite" className="row__note">
                    {micStatus}
                  </span>
                ) : null}
              </div>
              <div className="row__control">
                <Combobox
                  ariaLabel="Audio input"
                  className="row__combobox"
                  disabled={!recorder.micEnabled}
                  onChange={(audioInputId) => {
                    void onUpdateAudioInput(audioInputId)
                  }}
                  options={withSelected(
                    microphoneOptions,
                    settings.audioInputId,
                    selectedAudioInput?.label ?? 'Microphone not found',
                  )}
                  triggerTestId="recorder-audio-input-trigger"
                  value={settings.audioInputId}
                />
                <span
                  aria-label="Input level"
                  aria-valuemax={100}
                  aria-valuemin={0}
                  aria-valuenow={micLevelPercent}
                  className="recorder-panel__meter"
                  role="meter"
                >
                  <span
                    className={`recorder-panel__meter-fill ${
                      micLevelPercent > 85 ? 'recorder-panel__meter-fill--hot' : ''
                    }`}
                    style={{ transform: `scaleX(${micLevelPercent / 100})` }}
                  />
                </span>
                <button
                  className="button button--secondary recorder-panel__test-button"
                  data-testid="recorder-mic-check-button"
                  disabled={micCheckDisabled}
                  onClick={() => void toggleMicCheck()}
                  type="button"
                >
                  {micCheckActive ? 'Stop test' : 'Test input'}
                </button>
                <Switch
                  checked={recorder.micEnabled}
                  label="Capture audio"
                  onChange={() => void onToggleMicrophone()}
                  testId="recorder-audio-toggle-button"
                />
              </div>
            </div>

            <div className="row">
              <label className="row__copy" htmlFor="recorder-system-audio">
                <strong>System audio</strong>
              </label>
              <div className="row__control">
                <span className="row__value row__value--muted">
                  {systemAudioSupported
                    ? 'Sound playing on this computer'
                    : 'Not available on this computer'}
                </span>
                <Switch
                  checked={settings.systemAudioEnabled && systemAudioSupported}
                  disabled={!systemAudioSupported}
                  id="recorder-system-audio"
                  label="Record system audio"
                  onChange={(enabled) => void onUpdateSystemAudioEnabled(enabled)}
                />
              </div>
            </div>

            <div className="row">
              <div className="row__copy">
                <strong>Quality</strong>
              </div>
              <div className="row__control">
                <Combobox
                  ariaLabel="Recording quality"
                  className="row__combobox"
                  onChange={(preset) => {
                    void onUpdateQualityPreset(preset)
                  }}
                  options={qualityPresets.map((preset) => ({
                    value: preset,
                    label: qualityPresetLabel(preset),
                  }))}
                  value={settings.qualityPreset}
                />
              </div>
            </div>

            <div className="row">
              <div className="row__copy">
                <strong>Save to</strong>
              </div>
              <div className="row__control">
                <span className="row__value" title={settings.outputDirectory}>
                  {settings.outputDirectory}
                </span>
                <button
                  aria-label="Change recording folder"
                  className="button button--ghost button--small"
                  onClick={() => void onPickOutputDirectory()}
                  type="button"
                >
                  Change
                </button>
              </div>
            </div>
          </div>
        </>
      ) : (
        <>
          <div className="recorder-panel__clock">
            <strong className={`recorder-panel__timer recorder-panel__timer--${visualState}`}>
              {isPreparing ? (
                'Preparing…'
              ) : (
                <RecorderElapsed
                  key={`${recorder.activeOutputPath ?? 'idle'}:${recorder.status}:${recorder.elapsedLabel}`}
                  label={recorder.elapsedLabel}
                  status={recorder.status}
                />
              )}
            </strong>
            {pauseDisabled && !isPreparing && !isFinalizing && recorder.pauseNote ? (
              <p className="recorder-panel__pause-note">{recorder.pauseNote}</p>
            ) : null}
          </div>

          <dl className="row-list">
            <div className="row">
              <dt className="row__copy">Source</dt>
              <dd className="row__value" title={recorder.activeTarget}>
                {recorder.activeTarget}
              </dd>
            </div>
            <div className="row">
              <dt className="row__copy">Microphone</dt>
              <dd className="row__value">
                {!recorder.micEnabled
                  ? 'Audio off'
                  : micEnumerationUnavailable
                    ? 'No mic detected'
                    : selectedAudioInput?.label ?? 'Default input'}
              </dd>
            </div>
            <div className="row">
              <dt className="row__copy">System audio</dt>
              <dd className="row__value">
                {settings.systemAudioEnabled && systemAudioSupported ? 'On' : 'Off'}
              </dd>
            </div>
            <div className="row">
              <dt className="row__copy">Quality</dt>
              <dd className="row__value" title={recorder.activeEncoderLabel ?? undefined}>
                {qualityPresetLabel(recorder.qualityPreset)}
                {recorder.activeEncoderLabel ? (
                  <span className="row__aside">{recorder.activeEncoderLabel}</span>
                ) : null}
              </dd>
            </div>
            <div className="row">
              <dt className="row__copy">File</dt>
              <dd
                className="row__value row__path"
                data-testid="recorder-active-file"
                title={activePath}
              >
                <span className="row__path-folder">
                  {activePath.slice(0, filenameStart)}
                </span>
                <span className="row__path-name">{activePath.slice(filenameStart)}</span>
              </dd>
            </div>
          </dl>
        </>
      )}

      {isIdle &&
      ((micCheckError && !isMicrophoneBlocked(micCheckError)) || micEnumerationUnavailable) ? (
        <section className="notice notice--warning" role="status">
          <strong>
            {micEnumerationUnavailable
              ? 'Windows microphone unavailable'
              : 'Microphone test failed'}
          </strong>
          <p>
            {micEnumerationUnavailable
              ? 'Recording will continue without microphone narration until Windows exposes a usable microphone.'
              : micCheckError}
          </p>
        </section>
      ) : null}

      <div className="recorder-panel__actions">
        <button
          className={`button button--large recorder-panel__record-button ${
            isIdle ? 'button--record' : 'button--emphasis'
          }`}
          data-testid="recorder-record-button"
          disabled={isFinalizing}
          onClick={() => void onToggleRecording()}
          type="button"
        >
          {isFinalizing || isPreparing ? (
            <LoaderCircle
              aria-hidden="true"
              className="recorder-panel__spinner"
              size={18}
              strokeWidth={2}
            />
          ) : (
            <span
              aria-hidden="true"
              className={`recorder-panel__glyph ${
                isIdle ? '' : 'recorder-panel__glyph--stop'
              }`}
            />
          )}
          {isIdle ? 'Start recording' : isFinalizing ? 'Saving…' : 'Stop recording'}
          {recordShortcut && !isFinalizing ? (
            <Accelerator accelerator={recordShortcut.accelerator} platform={platform} />
          ) : null}
        </button>

        {!isIdle && !isFinalizing ? (
          <button
            className="button button--secondary button--large recorder-panel__pause-button"
            data-testid="recorder-pause-button"
            disabled={pauseDisabled}
            onClick={() => void onPauseResume()}
            title={
              pauseDisabled ? recorder.pauseNote ?? 'Pause is unavailable' : undefined
            }
            type="button"
          >
            {isPaused ? (
              <Play aria-hidden="true" size={17} strokeWidth={2} />
            ) : (
              <Pause aria-hidden="true" size={17} strokeWidth={2} />
            )}
            {isPaused ? 'Resume' : 'Pause'}
          </button>
        ) : null}
      </div>
    </section>
  )
}
