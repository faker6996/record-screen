import { MoonStar, SunMedium } from 'lucide-react'
import { useMemo, useRef } from 'react'
import { Combobox } from '../../../components/Combobox'
import { Segmented } from '../../../components/Segmented'
import { Switch } from '../../../components/Switch'
import type { AppSettings, RuntimeDiagnostics } from '../../../types/desktop'

type ThemeMode = 'dark' | 'light'

interface SettingsPanelProps {
  about: string
  checksForUpdates: boolean
  diagnostics: RuntimeDiagnostics
  hasSystemAudioSource: boolean
  onOpenRegionSelector: () => Promise<void>
  qualityPresets: string[]
  settings: AppSettings
  onPickOutputDirectory: () => Promise<void>
  onPreviewHud: () => Promise<void>
  onUpdateCheckForUpdates: (enabled: boolean) => void
  onUpdateThemeMode: (themeMode: ThemeMode) => void
  onPickScreenshotDirectory: () => Promise<void>
  onUpdateCustomRegion: (
    regionX: number,
    regionY: number,
    regionWidth: number,
    regionHeight: number,
  ) => Promise<void>
  onUpdateLaunchOnLogin: (enabled: boolean) => Promise<void>
  onUpdateOutputDirectory: (outputDirectory: string) => Promise<void>
  onUpdateQualityPreset: (qualityPreset: string) => Promise<void>
  onUpdateShowHudDuringRecording: (enabled: boolean) => Promise<void>
  onUpdateSystemAudioEnabled: (enabled: boolean) => Promise<void>
  themeMode: ThemeMode
}

function qualityPresetLabel(preset: string) {
  return preset.replace(' / ', ' · ')
}

export function SettingsPanel({
  about,
  checksForUpdates,
  diagnostics,
  hasSystemAudioSource,
  onOpenRegionSelector,
  qualityPresets,
  settings,
  onPickOutputDirectory,
  onPickScreenshotDirectory,
  onPreviewHud,
  onUpdateCheckForUpdates,
  onUpdateThemeMode,
  onUpdateCustomRegion,
  onUpdateLaunchOnLogin,
  onUpdateOutputDirectory,
  onUpdateQualityPreset,
  onUpdateShowHudDuringRecording,
  onUpdateSystemAudioEnabled,
  themeMode,
}: SettingsPanelProps) {
  const outputDirectoryRef = useRef<HTMLInputElement | null>(null)
  const regionXRef = useRef<HTMLInputElement | null>(null)
  const regionYRef = useRef<HTMLInputElement | null>(null)
  const regionWidthRef = useRef<HTMLInputElement | null>(null)
  const regionHeightRef = useRef<HTMLInputElement | null>(null)

  const qualityOptions = useMemo(
    () =>
      qualityPresets.map((preset) => ({
        value: preset,
        label: qualityPresetLabel(preset),
      })),
    [qualityPresets],
  )
  const systemAudioUnavailableReason = !diagnostics.supportsSystemAudio
    ? diagnostics.systemAudioNote
    : !hasSystemAudioSource
      ? 'This computer has no system-audio source to record right now.'
      : null
  const systemAudioToggleDisabled = systemAudioUnavailableReason !== null
  const customRegionDisabled = !diagnostics.supportsCustomRegion

  function commitOutputDirectory() {
    const nextOutputDirectory = outputDirectoryRef.current?.value.trim() ?? ''
    if (!nextOutputDirectory || nextOutputDirectory === settings.outputDirectory) {
      return
    }

    void onUpdateOutputDirectory(nextOutputDirectory)
  }

  function commitCustomRegion() {
    const rawX = Number(regionXRef.current?.value ?? settings.regionX)
    const rawY = Number(regionYRef.current?.value ?? settings.regionY)
    const rawWidth = Number(regionWidthRef.current?.value ?? settings.regionWidth)
    const rawHeight = Number(regionHeightRef.current?.value ?? settings.regionHeight)

    const regionX = Number.isFinite(rawX) ? Math.max(0, Math.round(rawX)) : settings.regionX
    const regionY = Number.isFinite(rawY) ? Math.max(0, Math.round(rawY)) : settings.regionY
    const regionWidth = Number.isFinite(rawWidth)
      ? Math.max(64, Math.round(rawWidth))
      : settings.regionWidth
    const regionHeight = Number.isFinite(rawHeight)
      ? Math.max(64, Math.round(rawHeight))
      : settings.regionHeight

    if (
      regionX === settings.regionX &&
      regionY === settings.regionY &&
      regionWidth === settings.regionWidth &&
      regionHeight === settings.regionHeight
    ) {
      return
    }

    void onUpdateCustomRegion(regionX, regionY, regionWidth, regionHeight)
  }

  return (
    <div className="settings-panel">
      <section className="settings-panel__section">
        <h2 className="section-title">General</h2>
        <div className="row-list">
          <div className="row">
            <div className="row__copy row__copy--wide">
              <strong>Appearance</strong>
            </div>
            <div className="row__control row__control--end">
              <Segmented
                ariaLabel="Theme mode"
                onChange={onUpdateThemeMode}
                options={[
                  {
                    value: 'dark',
                    label: 'Dark',
                    icon: <MoonStar aria-hidden="true" size={15} strokeWidth={1.9} />,
                  },
                  {
                    value: 'light',
                    label: 'Light',
                    icon: <SunMedium aria-hidden="true" size={15} strokeWidth={1.9} />,
                  },
                ]}
                value={themeMode}
              />
            </div>
          </div>
          <div className="row">
            <label className="row__copy row__copy--wide" htmlFor="settings-launch-on-login">
              <strong>Launch on login</strong>
              <span className="row__note">Starts quietly in the system tray.</span>
            </label>
            <div className="row__control row__control--end">
              <Switch
                checked={settings.launchOnLogin}
                id="settings-launch-on-login"
                label="Launch on login"
                onChange={(enabled) => void onUpdateLaunchOnLogin(enabled)}
              />
            </div>
          </div>
          <div className="row">
            <label className="row__copy row__copy--wide" htmlFor="settings-check-for-updates">
              <strong>Check for updates</strong>
              <span className="row__note">
                Asks GitHub at most once a day, when this window opens. Nothing is installed.
              </span>
            </label>
            <div className="row__control row__control--end">
              <Switch
                checked={checksForUpdates}
                id="settings-check-for-updates"
                label="Check for updates"
                onChange={onUpdateCheckForUpdates}
              />
            </div>
          </div>
          <div className="row">
            <label className="row__copy row__copy--wide" htmlFor="settings-show-hud">
              <strong>Show HUD while recording</strong>
              <span className="row__note">A small floating bar with the timer, pause and stop.</span>
            </label>
            <div className="row__control row__control--end">
              <button
                aria-label="Preview HUD"
                className="button button--ghost button--small"
                onClick={() => void onPreviewHud()}
                type="button"
              >
                Preview
              </button>
              <Switch
                checked={settings.showHudDuringRecording}
                id="settings-show-hud"
                label="Show HUD while recording"
                onChange={(enabled) => void onUpdateShowHudDuringRecording(enabled)}
              />
            </div>
          </div>
        </div>
      </section>

      <section className="settings-panel__section">
        <h2 className="section-title">Recording</h2>
        <div className="row-list">
          <div className="row">
            <div className="row__copy">
              <strong>Quality</strong>
            </div>
            <div className="row__control">
              <Combobox
                ariaLabel="Quality preset"
                className="row__combobox"
                onChange={(value) => {
                  void onUpdateQualityPreset(value)
                }}
                options={qualityOptions}
                value={settings.qualityPreset}
              />
            </div>
          </div>
          <div className="row">
            <label className="row__copy" htmlFor="settings-output-directory">
              <strong>Save recordings to</strong>
            </label>
            <div className="row__control">
              <input
                autoComplete="off"
                className="text-input settings-panel__directory-input"
                defaultValue={settings.outputDirectory}
                id="settings-output-directory"
                key={settings.outputDirectory}
                onBlur={commitOutputDirectory}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    commitOutputDirectory()
                  }
                }}
                placeholder="~/Movies/Record Screen"
                ref={outputDirectoryRef}
                spellCheck={false}
                type="text"
              />
              <button
                aria-label="Browse for recording folder"
                className="button button--secondary"
                onClick={() => {
                  void onPickOutputDirectory()
                }}
                type="button"
              >
                Browse
              </button>
            </div>
          </div>
          <div className="row">
            <div className="row__copy">
              <strong>Save screenshots to</strong>
            </div>
            <div className="row__control">
              <span className="row__value" title={settings.screenshotDirectory}>
                {settings.screenshotDirectory}
              </span>
              <button
                aria-label="Browse for screenshot folder"
                className="button button--secondary"
                onClick={() => {
                  void onPickScreenshotDirectory()
                }}
                type="button"
              >
                Browse
              </button>
            </div>
          </div>
          <div className="row">
            <label className="row__copy row__copy--wide" htmlFor="settings-system-audio">
              <strong>Include system audio</strong>
              <span className="row__note">{systemAudioUnavailableReason ?? 'Records the sound playing on this computer.'}</span>
            </label>
            <div className="row__control row__control--end">
              <Switch
                checked={settings.systemAudioEnabled && !systemAudioToggleDisabled}
                disabled={systemAudioToggleDisabled}
                id="settings-system-audio"
                label="Include system audio"
                onChange={(enabled) => void onUpdateSystemAudioEnabled(enabled)}
              />
            </div>
          </div>
        </div>
      </section>

      <section className="settings-panel__section">
        <h2 className="section-title">Custom region</h2>
        <div className="row-list">
          <div className="row settings-panel__region">
            <div className="settings-panel__region-fields">
              <label className="settings-panel__region-field">
                <span>X</span>
                <input
                  className="text-input"
                  defaultValue={settings.regionX}
                  disabled={customRegionDisabled}
                  key={`regionX-${settings.regionX}`}
                  min={0}
                  onBlur={commitCustomRegion}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      commitCustomRegion()
                    }
                  }}
                  ref={regionXRef}
                  type="number"
                />
              </label>
              <label className="settings-panel__region-field">
                <span>Y</span>
                <input
                  className="text-input"
                  defaultValue={settings.regionY}
                  disabled={customRegionDisabled}
                  key={`regionY-${settings.regionY}`}
                  min={0}
                  onBlur={commitCustomRegion}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      commitCustomRegion()
                    }
                  }}
                  ref={regionYRef}
                  type="number"
                />
              </label>
              <label className="settings-panel__region-field">
                <span>Width</span>
                <input
                  className="text-input"
                  defaultValue={settings.regionWidth}
                  disabled={customRegionDisabled}
                  key={`regionWidth-${settings.regionWidth}`}
                  min={64}
                  onBlur={commitCustomRegion}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      commitCustomRegion()
                    }
                  }}
                  ref={regionWidthRef}
                  type="number"
                />
              </label>
              <label className="settings-panel__region-field">
                <span>Height</span>
                <input
                  className="text-input"
                  defaultValue={settings.regionHeight}
                  disabled={customRegionDisabled}
                  key={`regionHeight-${settings.regionHeight}`}
                  min={64}
                  onBlur={commitCustomRegion}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      commitCustomRegion()
                    }
                  }}
                  ref={regionHeightRef}
                  type="number"
                />
              </label>
            </div>
            <button
              className="button button--secondary"
              disabled={customRegionDisabled}
              onClick={() => {
                void onOpenRegionSelector()
              }}
              type="button"
            >
              Select on screen
            </button>
          </div>
        </div>
        <p className="settings-panel__hint">
          {customRegionDisabled
            ? diagnostics.customRegionNote
            : 'Choose Region on the Record page to record this area.'}
        </p>
      </section>

      <p className="settings-panel__about">{about}</p>
    </div>
  )
}
