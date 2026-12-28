# Record Screen — Desktop UI Rules (`apps/desktop`)

These rules govern all frontend UI/UX, styling, motion, accessibility, and interaction work inside `apps/desktop/`. They distill the project's **Operate-mode** desktop tool aesthetic and engineering standards.

## 1. Design Mode & Visual Restraint (Operate Mode)

- **Workspace-first clarity:** This is a high-frequency desktop recording utility, not a marketing site. Optimize for legibility, fast state scanning, and low visual noise across long sessions.
- **Single header hierarchy:** `StageHeader` renders the only `<h1>` of a page. `App.tsx` renders it for the secondary tabs (`Recent`, `Settings`, `Shortcuts`, `Permissions`); `RecorderPanel` and `ScreenshotPanel` render their own because it carries the Record/Screenshot switch. Feature panels MUST NOT render a second duplicate title/subtitle block underneath it.
- **Shared page parts:** Build pages from `StageHeader`, `.row-list` / `.row`, `Segmented`, `Switch` and `.button--*` before adding new CSS. A page is a header plus bordered row lists; never put a card inside a card.
- **The main button stays put:** On the Record page the idle tiles and the live clock have the same height, and both states show five rows, so Start and Stop sit in the same place.
- **No stacked status summaries:** Summarize readiness or counts in at most one concise bar above a list (e.g., `PermissionsPanel` has one summary bar + list, never multiple stacked banners).
- **Theme parity & persistence:** Every surface, border, status pill, and control MUST work cleanly in both `body[data-theme='dark']` and `body[data-theme='light']` using semantic tokens from `styles/foundation/tokens.css`. Persist user theme preference in `localStorage` (`record-screen:theme-mode`) with `prefers-color-scheme` fallback.

## 2. Design Tokens, Surfaces & Geometry

- **Never hardcode raw colors** inside feature CSS (`styles/blocks/`). Use tokens from `styles/foundation/tokens.css` (`--color-surface-*`, `--color-control-*`, `--color-border-*`, `--color-text-*`, `--color-accent`, `--color-success`, `--color-warning`, `--color-danger`, `color-mix(...)`).
- **Flat surfaces:** No gradients, glows, blur or uppercase micro-labels. Separate areas with a 1px border or a flat tint. Only menus, modals and the active segment may cast a shadow.
- **Red means recording:** Use `--color-record` / `--color-accent` only for recording (start button, live state, region outline) and the app mark. Selected items, switches and other primary buttons use `--color-emphasis`; deletion uses `--color-danger`; focus uses `--color-focus-ring`.
- **Unified radius tokens:**
  - Cards / rows / panels: `var(--radius-card)` (`12px`)
  - Buttons / inputs / comboboxes / icon actions: `var(--radius-control)` (`8px`)
  - Modals / top-level panels: `var(--radius-modal)` (`14px`)
  - Pills / switches / record button: `var(--radius-pill)` (`999px`)
- **Theme browser chrome:** Keep `::selection`, `caret-color: var(--color-accent)`, and thin themed scrollbars (`scrollbar-width: thin`) aligned with the active theme.

## 3. Typography, Spacing & Data Precision

- **Bundled font:** IBM Plex Sans is shipped with the app (`@fontsource-variable/ibm-plex-sans`, Latin and Vietnamese included), so every platform renders the same.
- **Tracking floor:** Never set negative `letter-spacing` tighter than `-0.03em` on headings or `-0.025em` on timers. Avoid `-0.05em` to `-0.08em`.
- **Line height:** Headings use `line-height: 1.12–1.2` (never `< 1.05`, which clips descenders and diacritics). Body copy uses `1.5–1.6`.
- **Fixed Operate-mode scale:** Prefer fixed `rem` sizes for desktop tool headings (`1.375rem` page titles, `0.9rem` rows, `3.5rem` live timer) over volatile fluid `clamp()` jumps.
- **Tabular numerals:** Always apply `font-variant-numeric: tabular-nums` to timers, percentages, counts, file sizes, timestamps, region coordinates/dimensions, and keyboard badges.
- **Overflow hardening:** All dynamic labels (window titles, audio device names, file paths, modal titles) MUST use `min-width: 0` + `overflow: hidden; text-overflow: ellipsis; white-space: nowrap` (or `overflow-wrap: anywhere` for full output paths).

## 4. Motion & Tactile Feedback

- **Custom curves only:** Never use raw `ease` for UI transitions. Use tokens from `tokens.css`:
  - `var(--ease-out)` (`cubic-bezier(0.23, 1, 0.32, 1)`) for entrances, hovers, presses, toggles, dropdowns, and modals.
  - `var(--ease-in-out)` (`cubic-bezier(0.77, 0, 0.175, 1)`) for symmetrical movement.
  - Durations: `--duration-fast` (`140ms`), `--duration-base` (`180ms`), `--duration-modal` (`220ms`). Stay under `300ms` for interactive UI.
- **Tactile press feedback:** Interactive buttons, icon actions, combobox triggers, sidebar nav items, and the record/pause buttons MUST provide subtle `:active:not(:disabled)` scale feedback (`scale(0.94)`–`scale(0.99)` depending on size).
- **No jumpy navigation:** Sidebar nav items MUST NOT translate horizontally on hover (`translateX`); change background and text color cleanly instead.
- **Popover & modal entrances:** Dropdown menus open from `transform-origin: top center` (`opacity` + slight `translateY`/`scale`, `160ms var(--ease-out)`). Modals fade backdrop and subtly lift/scale the dialog (`180–220ms var(--ease-out)`).
- **No endless animation while recording:** A pulsing dot repaints at 60 fps and cost most of a CPU core together with the encoder. The recording dot is static; the running timer shows that recording is alive. Endless loops are only for spinners that last seconds.
- **Reduced motion:** Keep the global `@media (prefers-reduced-motion: reduce)` rule in `styles/foundation/base.css` intact so all animations and transitions collapse cleanly for motion-sensitive users.

## 5. Accessibility, Keyboard & Modal Behavior

- **Universal `:focus-visible`:** Every interactive control — including custom checkboxes (`input:focus-visible + .ui`), custom toggle wrappers (`:has(input:focus-visible)`), sidebar nav items, icon buttons, close buttons, and record/pause controls — MUST display a clear `2px solid var(--color-focus-ring)` focus ring with `outline-offset: 2px`.
- **Dialog semantics:** Every modal overlay MUST set `role="dialog"`, `aria-modal="true"`, a descriptive `aria-label`, close on `Escape` (topmost dialog first, respecting in-flight actions), and close on backdrop click.
- **Icon-only controls:** Every icon-only button MUST provide an explicit `aria-label` (e.g., `Close preview`, `Move <file> to Trash`).
- **Navigation & toggle state:** Use `aria-current="page"` on the active sidebar tab and `aria-pressed` on toggle/segmented buttons.
- **Shortcut capture ergonomics:** Pressing bare `Escape` cancels shortcut editing; pressing bare `Enter` saves a valid draft accelerator.

## 6. CSS Architecture & BEM Discipline

- Keep the 3-layer CSS structure in `apps/desktop/src/styles/`:
  - `foundation/` (`tokens.css`, `base.css`): tokens, resets, base element rules, reduced motion.
  - `shared/` (`primitives.css`, `combobox.css`): reusable feature-agnostic UI primitives.
  - `blocks/` (`launcher.css`, `recorder-panel.css`, `sessions-panel.css`, `settings-panel.css`, `shortcut-panel.css`, `permissions-panel.css`, `hud.css`, `region-selector.css`, `target-preview.css`): one file per feature panel or Tauri surface window.
- Follow BEM naming (`.block`, `.block__element`, `.block--modifier`). Avoid deep descendant chains and cross-block overrides.
- Ensure loading/error full-viewport states explicitly declare `display: grid; place-items: center;`.

## 7. Multi-Surface & Runtime Stability Invariants

- **Four Tauri surfaces:** `main`, `hud`, `region-selector`, `target-preview` (see `src/app/surfaces.ts`). Overlay surfaces (`hud`, `region-selector`, `target-preview`) must keep transparent backgrounds in `base.css`.
- **Region selector guard:** Always validate minimum drag size on the raw pointer rect BEFORE clamping to minimum region dimensions (`64×64`) so accidental single clicks never overwrite the user's region. Flip the dimension badge inside the box when near the top screen edge.
- **Optimistic state rollback:** Any optimistic recorder state transition (start/stop) MUST roll back to the previous snapshot and surface an actionable error if the backend IPC command rejects.
- **E2E contract:** Never break `data-testid` attributes or headings/labels verified by `apps/desktop/e2e/recorder-smoke.spec.ts` (`recorder-record-button`, `recorder-status-pill`, `recorder-audio-toggle-button`, `recorder-audio-input-trigger`, `recorder-capture-target-trigger`, `recorder-mic-check-button`, `recorder-pause-button`, `recorder-active-file`, `recorder-source-desktop|window|region`, `launcher-screenshot-button`, the main button labels `Start recording` / `Stop recording`, and state headings `Ready to Record`, `Preparing Recorder`, `Recording`, `Paused`, `Finalizing`).

## 8. Verification Gate

Before finishing any UI change in `apps/desktop`, run:

1. `npm run lint`
2. `npm run build:web`
3. `npm run test:e2e:web` (run standalone, not concurrently with heavy Rust builds)
