# Báo Cáo Đọc Hiểu Dự Án Record Screen

Ngày cập nhật: 2026-11-30  
Phiên bản mã nguồn: `v0.1.37`

## 1. Tổng quan

`Record Screen` là ứng dụng quay màn hình desktop đa nền tảng (**macOS**, **Windows**, **Linux**), xây dựng bằng **Tauri v2 + Rust (edition 2024) + React 19 / TypeScript (Vite 7)**.

Ứng dụng được thiết kế như một desktop shell hoàn chỉnh (không phải web app bọc đơn giản), bao gồm:

- **Launcher** (`main`) với 5 tab: `Record`, `Recent`, `Settings`, `Shortcuts`, `Permissions`
- **Floating HUD** (`hud`) gọn nhẹ hiện khi đang quay
- **Region Selector Overlay** (`region-selector`) kéo/di chuyển/resize vùng quay tùy chỉnh trên màn hình
- **Target Preview Overlay** (`target-preview`) hiển thị badge màn hình hoặc khung viền vùng quay tùy chỉnh
- **Global Shortcuts** lưu xuống ổ đĩa, đổi trực tiếp trên UI và có rollback tự động khi đăng ký thất bại
- **System Tray** đồng bộ theo trạng thái recorder, ẩn cửa sổ thay vì thoát hẳn, và tự động finalize bản ghi trước khi thoát app
- **Native Capture Backends** tách riêng cho từng hệ điều hành
- **Thư viện clip gần đây** quét file thực tế trên ổ đĩa, phát preview trực tiếp qua local HTTP Range server (`src-tauri/src/preview_server.rs`), mở file, mở thư mục, lưu bản sao và chuyển vào thùng rác

## 2. Triết lý kiến trúc & Sơ đồ tổng thể

- **Rust** là *source of truth* cho state machine, cấu hình, phím tắt và vòng đời quay.
- **React** đóng vai trò *control surface*, hiển thị snapshot và gửi lệnh qua `desktop-client.ts` (có kèm mock mode cho `npm run dev:web` và Playwright E2E).
- **Tauri v2** quản lý 4 window surfaces, ACL capabilities, `protocol-asset`, system tray, global shortcuts và event bridge.
- Mỗi hệ điều hành có crate `capture-*` riêng biệt, giao tiếp qua trait chung trong `crates/capture`.

```mermaid
flowchart TD
  UI["apps/desktop (React 19 + Vite)\nmain | hud | region-selector | target-preview"]
  SHELL["src-tauri (Tauri v2 Shell)\nAppState | Recording | Windows | Tray | Shortcuts | Diagnostics"]
  CORE["crates/app-core\nRecorderStatus: Idle / Recording / Paused / Finalizing"]
  CAP["crates/capture\nCaptureController & Backend Registries"]
  STOR["crates/storage | shortcuts | permissions"]
  MAC["crates/capture-macos\nScreenCaptureKit / SCRecordingOutput / AVAssetWriter"]
  WIN["crates/capture-windows\nWGC / Direct3D11 / Media Foundation / WASAPI"]
  LIN["crates/capture-linux\nGStreamer X11 / Wayland Portal + PipeWire"]

  UI <-->|invoke & Tauri events| SHELL
  SHELL --> CORE
  SHELL --> CAP
  SHELL --> STOR
  CAP --> MAC
  CAP --> WIN
  CAP --> LIN
```

## 3. Cấu trúc Workspace

| Thành phần | Trách nhiệm chính | Trạng thái |
| :--- | :--- | :--- |
| `apps/desktop` | Giao diện React 19 (4 surfaces), hooks state, E2E Playwright | Hoạt động đầy đủ |
| `src-tauri` | Desktop shell, 38 commands, window manager, tray, diagnostics, mic check, library, launch-on-login | Hoạt động đầy đủ |
| `crates/app-core` | State machine 4 trạng thái (`Idle`, `Recording`, `Paused`, `Finalizing`), `BootstrapSnapshot`, `RecorderSnapshot` | Hoạt động đầy đủ |
| `crates/capture` | Trait `CaptureController`, registry chọn backend Capture/Audio/Encoder, chấm điểm chọn mic/system audio | Hoạt động đầy đủ |
| `crates/capture-macos` | `ScreenCaptureKit` / `SCRecordingOutput` (macOS 15+), `composite_desktop` đa màn hình, Core Audio | Hoạt động (native) |
| `crates/capture-windows` | `Windows.Graphics.Capture` + D3D11 composite/crop + Media Foundation + WASAPI | Hoạt động (native) |
| `crates/capture-linux` | X11/XWayland GStreamer (`ximagesrc` + `pulsesrc` + `audiomixer`) & Wayland ScreenCast Portal + PipeWire | X11 ổn định; Wayland-only đang hardening |
| `crates/storage` | Lưu/đọc `settings.json` (merge defaults) và `shortcuts.json`, kiểm tra quyền ghi output | Hoạt động đầy đủ |
| `crates/shortcuts` | 4 action phím tắt toàn cục và tổ hợp mặc định | Hoạt động đầy đủ |
| `crates/permissions` | Kiểm tra, yêu cầu quyền và mở cài đặt hệ thống trên macOS, Windows, Linux | Hoạt động đầy đủ |
| `crates/audio`, `encoder`, `export`, `telemetry` | Khung crate dự phòng cho giai đoạn tách module cross-platform sau này | Placeholder |

## 4. Vòng đời quay (Runtime Flow)

```mermaid
sequenceDiagram
  participant UI as React UI (Launcher / HUD)
  participant Tauri as src-tauri (recording.rs)
  participant Core as AppCore
  participant Backend as CaptureController (OS Native)

  UI->>Tauri: invoke("toggle_recording")
  Tauri->>Core: start_recording() -> status=Recording (preparing)
  Tauri-->>UI: emit("recorder://state-changed")
  Tauri->>Backend: spawn thread -> backend.start(RecordingOptions)
  Backend-->>Tauri: ActiveRecording (encoder, can_pause)
  Tauri->>Core: complete_recording_startup()
  Tauri-->>UI: emit("recorder://state-changed") + sync HUD/Tray
  UI->>Tauri: invoke("toggle_recording") (Stop)
  Tauri->>Core: begin_finalizing() -> status=Finalizing
  Tauri-->>UI: emit("recorder://state-changed")
  Tauri->>Backend: spawn finalizer -> controller.stop()
  Backend-->>Tauri: RecordingArtifact (path, duration, bytes)
  Tauri->>Core: finish_recording() -> status=Idle
  Tauri-->>UI: emit("recorder://state-changed") + emit("recorder://recent-sessions-refresh-requested")
```

Điểm quan trọng về độ ổn định runtime:

- **Chống bấm đúp:** Debounce `900ms` ở `toggle_recording` khi đang `Idle`.
- **Hủy lúc đang chuẩn bị:** Nếu dừng trong lúc `RecordingRuntime::Starting`, cờ `cancel` sẽ dọn dẹp controller và xóa file rỗng.
- **Startup Watchdog:** Ghi log cảnh báo nếu native controller khởi động quá `15s`.
- **Thoát app an toàn:** `RunEvent::ExitRequested` gọi `finalize_active_recording_before_exit` để đóng file MP4 sạch trước khi thoát. Nếu file đang được finalize ở thread nền, việc thoát được hoãn (`prevent_exit`) và tự tiếp tục khi finalize xong.
- **Tauri v2 Security & ACL:**
  - `src-tauri/capabilities/default.json` cấp quyền `core:default` cho cả 4 cửa sổ (`main`, `hud`, `region-selector`, `target-preview`).
  - `src-tauri/src/preview_server.rs` cung cấp HTTP `200`/`206 Partial Content` streaming trên `127.0.0.1` với token tạm để `<video>` phát mượt và tua tức thì trên cả WebKitGTK Linux, WKWebView macOS và WebView2 Windows.
  - `src-tauri/src/main.rs` tự động thiết lập `WEBKIT_DISABLE_DMABUF_RENDERER`, `WEBKIT_GST_DMABUF_SINK_DISABLED`, `WEBKIT_GST_DISABLE_GL_SINK` khi phát hiện GPU NVIDIA trên Linux để tránh lỗi màn hình xanh YUV của WebKitGTK 4.1.

## 5. Đặc tả chi tiết theo nền tảng

### 5.1. Linux (`crates/capture-linux`)

- **X11 / XWayland (Production):**
  - Pipeline GStreamer `ximagesrc` + `pulsesrc` (+ `audiomixer` khi bật đồng thời mic và system audio).
  - Bảo toàn tỷ lệ khung hình (`pixel-aspect-ratio=1/1`, kích thước chẵn chia hết cho 2) cho đa màn hình (`Full desktop`), từng màn hình (`monitor:*`), cửa sổ (`window:*`) và vùng chọn (`region:custom`).
  - Clamp tọa độ nguồn vào biên virtual desktop để tránh `ximagesrc` crash khi cửa sổ/vùng vượt mép.
  - Hỗ trợ offset đa màn hình cho `Custom region` trên cả capture và overlay preview.
  - Cache kết quả `gst-inspect-1.0` trong `OnceLock` và tự động chọn AAC encoder (`voaacenc` -> `avenc_aac` -> `fdkaacenc` -> `faac`).
  - Khám phá thiết bị âm thanh hỗ trợ cả `pactl` và PipeWire `wpctl` (giữ đủ cả microphone lẫn `.monitor` loopback source).
- **Wayland-only:**
  - Đàm phán `xdg-desktop-portal` ScreenCast (`CreateSession` -> `SelectSources` -> `Start` -> `OpenPipeWireRemote`), lưu `wayland_restore_token`, xuất parent handle qua `gdk_wayland_window_export_handle`, và chạy `pipewiresrc`.
  - Vẫn cần hardening thêm trên nhiều tổ hợp compositor / GPU và chưa hỗ trợ system-audio mixing trực tiếp trên nhánh này.

### 5.2. macOS (`crates/capture-macos`)

- Dùng `ScreenCaptureKit` / `SCRecordingOutput` trên macOS 15+ cho display, monitor, custom region, microphone và system audio (khóa nút pause trên direct lane không hỗ trợ pause).
- Multi-display `Full desktop` dùng `composite_desktop` (nhiều `SCStream` + `AVAssetWriter`), chuẩn hóa timestamp audio để tránh lỗi metadata duration.
- Chặn khởi động sớm khi quyền microphone bị từ chối ở TCC.
- `mic_check` live level hiện tạm trả về `unsupported` trên native macOS runtime.

### 5.3. Windows (`crates/capture-windows`)

- Stack thuần native: `Windows.Graphics.Capture` (WGC) + Direct3D11 + `Media Foundation` + `WASAPI`.
- Hỗ trợ ghép đa màn hình D3D11 cho `Full desktop`, crop native cho `Custom region`, trộn `mic + loopback` và đo mức mic trực tiếp qua WASAPI worker.

## 6. Kiểm thử & Đóng gói

- **Rust Workspace Tests:** `cargo test --workspace` biên dịch và pass toàn bộ trên các nền tảng host.
- **Linux Live Smoke Tests:** `crates/capture-linux/tests/smoke.rs` kiểm chứng quay thực tế tạo file MP4 hợp lệ (H.264 + AAC) cho `full-desktop`, `monitor:*`, `region:custom`, cả có mic lẫn không mic.
- **Frontend:** `npm run lint`, `npm run build:web`, và E2E Playwright (`npm run test:e2e:web`).
- **Đóng gói phát hành:** `.dmg` + Homebrew Cask (macOS), NSIS `.exe` (Windows), `.deb` + APT repo (Linux, khai báo đủ `gstreamer1.0-plugins-bad` trong `tauri.conf.json`).

## 7. Khoảng trống còn lại cho các pha tiếp theo

- Hardening hoàn thiện nhánh **Linux pure Wayland** (system-audio mixing, custom region, kiểm thử diện rộng GNOME/KDE/NVIDIA).
- Triển khai live **Mic Check** trên native macOS runtime và resampling/format conversion cho dual-audio composite đa màn hình macOS.
- Hiện thực hóa các crate placeholder (`export`, `telemetry`) khi mở rộng workflow biên tập/xuất clip và benchmark chuyên sâu.
