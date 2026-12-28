# Frontend Styleguide

Tai lieu nay mo ta kien truc CSS va quy uoc UI cua `apps/desktop`.
Cac quy tac thuc thi chi tiet cho agent khi chinh sua frontend duoc luu tai [`apps/desktop/AGENTS.md`](../../apps/desktop/AGENTS.md).

## Muc tieu

UI cua Record Screen theo phong cach **Operate mode** (cong cu desktop chinh xac, it nhieu thi giac, de quet trang thai trong phien lam viec dai). CSS phai de doc, tach lop ro rang va dung chung he thong design token cho ca hai che do Dark/Light.

## Cau truc thu muc

```text
apps/desktop/src/styles/
  foundation/
    tokens.css           # Mau sac (dark/light), motion curves/durations, border-radius tokens
    base.css             # Reset, surface backgrounds, ::selection, caret-color, prefers-reduced-motion
  shared/
    primitives.css       # .stage-page, .stage-header, .row-list/.row, .button, .segmented, .switch, .notice, .status-pill, .kbd
    combobox.css         # Custom accessible combobox + popover entrance animation
  blocks/
    launcher.css         # Shell 2 cot (sidebar + stage), loading/error states, custom scrollbar
    recorder-panel.css   # Trang Record: 3 o chon nguon, dong ho, nut Start/Stop, muc am mic
    sessions-panel.css   # Danh sach clip gan day, video preview modal, confirm dialog
    settings-panel.css   # O nhap thu muc, toa do vung quay
    shortcut-panel.css   # Inline shortcut editor, canh bao phim bi chiem
    permissions-panel.css# Thanh tom tat quyen + danh sach kiem tra quyen he thong
    hud.css              # Cua so HUD noi khi dang quay
    region-selector.css  # Overlay keo chon vung quay tuy chinh
    target-preview.css   # Overlay highlight man hinh / vung quay da chon
  index.css
```

## Design Tokens (`foundation/tokens.css`)

- **Mau sac & Theme:** Luon dung semantic token (`--color-surface-*`, `--color-control-*`, `--color-border-*`, `--color-text-*`, `--color-accent`, `--color-success`, `--color-warning`, `--color-danger`) thay vi hardcode ma mau. Moi block phai hien thi ro rang o ca `body[data-theme='dark']` va `body[data-theme='light']`.
- **Be mat phang:** Khong gradient, glow, blur hay nhan chu in hoa. Tach vung bang vien 1px hoac mau nen phang.
- **Mau do chi danh cho viec quay:** `--color-record`, `--color-accent`. Muc dang chon, cong tac, nut chinh khac dung `--color-emphasis`; xoa dung `--color-danger`; focus dung `--color-focus-ring`.
- **Border Radius:**
  - `--radius-card: 12px` — card, row, container danh sach
  - `--radius-control: 8px` — button, input, combobox trigger, icon action
  - `--radius-modal: 14px` — modal dialog, top-level panel
  - `--radius-pill: 999px` — status pill, toggle switch, HUD
- **Motion Curves & Durations:**
  - `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` — hover, press, toggle, dropdown, modal entrance
  - `--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)` — chuyen dong doi xung
  - `--duration-fast: 140ms`, `--duration-base: 180ms`, `--duration-modal: 220ms`
  - Khong dung `ease` mac dinh cho tuong tac UI va luon giu `@media (prefers-reduced-motion: reduce)` trong `base.css`.

## Typography & Hierarchy

- **Font dong goi san:** IBM Plex Sans (`@fontsource-variable/ibm-plex-sans`, co bo chu tieng Viet) nen moi may hien thi giong nhau.
- **Mot tieu de duy nhat cho moi tab:** `StageHeader` render `<h1>` duy nhat cua trang: `App.tsx` dung cho cac tab phu, `RecorderPanel` va `ScreenshotPanel` tu render vi header co nut chuyen Record/Screenshot. Panel ben trong khong lap lai tieu de `<h3>` trung lap.
- **Gioi han tracking & line-height:** Khong keo `letter-spacing` am hon `-0.03em` cho tieu de hay `-0.025em` cho timer; giu `line-height` tu `1.12` tro len de tranh cat dau/descender.
- **Tabular numerals:** Dung `font-variant-numeric: tabular-nums` cho dong ho dem gio, phan tram mic, kich thuoc vung quay, dung luong file, so luong muc va `<kbd>`.
- **Chong tran chu:** Cac nhan dong (ten cua so, thiet bi am thanh, ten file) phai co `min-width: 0` + `overflow: hidden; text-overflow: ellipsis; white-space: nowrap`.

## Tuong tac & Accessibility

- **Tactile press:** Moi nut va control tuong tac co phan hoi nhan `:active:not(:disabled)` (`scale(0.94)`–`scale(0.99)`). Sidebar nav khong dich ngang (`translateX`) khi hover.
- **Focus ring dong nhat:** Moi phan tu tuong tac (gom ca checkbox tuy chinh, toggle switch qua `:has(input:focus-visible)`, nut dong modal, nut icon) phai hien thi `outline: 2px solid var(--color-focus-ring); outline-offset: 2px`.
- **Modal:** Phai co `role="dialog"`, `aria-modal="true"`, `aria-label`, dong bang phim `Escape` va click backdrop.
- **Icon-only button:** Bat buoc co `aria-label` mo ta ro hanh dong.

## Quy uoc BEM & Phan loai file

- `foundation/` chi chua token, reset, base element styles.
- `shared/` chi chua primitive dung chung nhieu noi, khong gan logic business cu the.
- `blocks/` moi feature panel hoac Tauri surface window co 1 file rieng, dat class theo BEM (`.block`, `.block__element`, `.block--modifier`).
- Tranh selector long sau (`.launcher .panel .title`) va khong override cheo giua cac block.

## Checklist khi them hoac sua UI

1. Xac dinh style thuoc `foundation`, `shared`, hay `blocks`.
2. Dung token trong `tokens.css`, kiem tra ca Dark va Light mode.
3. Kiem tra `:focus-visible`, `Escape`/backdrop cho modal, `ellipsis` cho chuoi dai, `tabular-nums` cho so lieu.
4. Giu nguyen cac `data-testid` va heading contract trong `apps/desktop/e2e/recorder-smoke.spec.ts`.
5. Chay kiem chung:
   - `npm run lint`
   - `npm run build:web`
   - `npm run test:e2e:web`
