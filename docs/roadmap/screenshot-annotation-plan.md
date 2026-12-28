# Kế hoạch: Chụp màn hình và chú thích ảnh

Trạng thái: chạy được trên Linux X11, chưa kiểm chứng trên Wayland/Windows/macOS · Ngày lập: 2026-12-28 · Phiên bản nền: 0.1.38

## 1. Mục tiêu

Bấm **Print**, kéo chuột chọn một vùng, vẽ chú thích ngay tại chỗ, rồi copy vào clipboard hoặc lưu file. Không phải mở thêm cửa sổ hay ứng dụng nào khác.

### Luồng sử dụng

1. Người dùng bấm `Print`, bấm nút **Screenshot** trong launcher, hoặc chọn mục trong tray.
2. App chụp ngay toàn bộ màn hình rồi phủ ảnh đó lên từng màn hình. Mọi thứ "đóng băng", nên menu đang mở hay tooltip vẫn chụp được.
3. Người dùng **kéo chuột để chọn vùng**. Phần ngoài vùng tối đi, kích thước hiện theo pixel thật. Kéo cạnh hoặc góc để chỉnh, kéo bên trong để di chuyển.
4. Thanh công cụ hiện cạnh vùng chọn. Người dùng vẽ khung đỏ, mũi tên, chữ, làm mờ...
5. Kết thúc bằng một trong các cách:
   - `Enter` hoặc `Ctrl+C`: copy vào clipboard rồi đóng.
   - `Ctrl+S`: lưu nhanh vào thư mục ảnh rồi đóng.
   - `Ctrl+Shift+S`: chọn nơi lưu. Hủy hộp thoại thì quay lại đúng chỗ đang vẽ.
   - `Esc`: đóng ngay, không lưu. Riêng khi đang kéo dở hoặc đang gõ chữ thì hủy thao tác đó trước.

### Ngoài phạm vi bản đầu

- Chọn một vùng trải qua nhiều màn hình. (Đã có sau bản đầu trên Linux X11, xem mục 4.)
- Chụp cuộn trang, OCR, tải ảnh lên mạng, ghim ảnh lên màn hình.
- Mở lại ảnh đã lưu để sửa tiếp.

## 2. Công cụ chỉnh sửa

| Công cụ | Phím | Hành vi |
|---|---|---|
| Chọn / di chuyển | `V` | Chọn hình đã vẽ, kéo để di chuyển, `Delete` để xóa |
| Khung chữ nhật | `R` | Mặc định, viền đỏ. Giữ `Shift` để ra hình vuông |
| Elip | `O` | Giữ `Shift` để ra hình tròn |
| Mũi tên | `A` | Giữ `Shift` để khóa góc 45° |
| Đường thẳng | `L` | Giữ `Shift` để khóa góc 45° |
| Bút vẽ tự do | `P` | Nét được làm mượt |
| Bút dạ quang | `H` | Nét to, trong mờ |
| Chữ | `T` | Bấm để gõ, `Shift+Enter` xuống dòng, bấm ra ngoài để chốt |
| Đánh số bước | `N` | Mỗi lần bấm đặt số tiếp theo trong vòng tròn |
| Làm mờ | `B` | Pixelate vùng chọn để che thông tin nhạy cảm |

- 6 màu, mặc định đỏ `#ef4444`; 3 cỡ nét. Lựa chọn cuối được nhớ cho lần sau.
- `Ctrl+Z` hoàn tác, `Ctrl+Shift+Z` hoặc `Ctrl+Y` làm lại. Chỉ áp dụng cho chú thích, không đổi vùng chọn.
- Nét vẽ và chữ giữ nguyên kích thước nhìn thấy trên màn hình HiDPI.
- Làm mờ phải ghi đè pixel thật trong ảnh xuất ra. Không được chỉ phủ hiệu ứng CSS, và không có khối nào nhỏ tới mức giữ lại pixel gốc. Pixelate vẫn có thể bị suy đoán với chữ ngắn, dễ đoán; mật khẩu hay mã bí mật nên cắt hẳn khỏi vùng chọn.

## 3. Hiện trạng và ràng buộc

Đã kiểm tra trên code và máy phát triển (X11, XFCE):

| Phát hiện | Ảnh hưởng | Cách xử lý |
|---|---|---|
| XFCE đang giữ `Print` cho `xfce4-screenshooter -r -c` | App không đăng ký được phím này | Báo rõ phím bị chiếm; hỗ trợ lệnh `record-screen-desktop --screenshot` để gán trong cài đặt bàn phím của hệ điều hành. Không tự sửa cấu hình hệ thống |
| `register_shortcuts` dừng ở lỗi đầu tiên | `Print` bị chiếm sẽ làm hỏng các phím sau nó | Đăng ký từng phím độc lập, gom lỗi lại để hiển thị |
| `parse_shortcut_accelerator` chưa biết `Print` | Người dùng không gán lại được | Thêm `Print` / `PrintScreen` |
| App chưa giới hạn một tiến trình | `--screenshot` sẽ mở app thứ hai | Thêm `tauri-plugin-single-instance` |
| Đa số máy Mac không có phím Print | Không có phím mặc định dùng được | macOS mặc định `Cmd+Shift+2` |
| Wayland thuần không cho app tự chụp | Không dùng được cách của X11 | Dùng `org.freedesktop.portal.Screenshot`; hệ thống có thể hỏi quyền |

## 4. Kiến trúc

```mermaid
flowchart LR
  K["Print / tray / nút bấm / --screenshot"] --> S["src-tauri/screenshot.rs<br/>phiên chụp, cửa sổ overlay"]
  S --> C["crates/screenshot<br/>chụp, PNG, clipboard"]
  S -->|"1 cửa sổ phủ mọi màn hình, hoặc 1 cửa sổ mỗi màn hình"| O["ScreenshotSurface (React)<br/>chọn vùng, vẽ, xuất PNG"]
  O -->|"PNG byte thô qua IPC"| S
  S --> CB["Clipboard"]
  S --> F["File PNG"]
```

**Các quyết định chính**

- **Chụp trước, mở overlay sau.** Overlay không bao giờ lọt vào ảnh, và người dùng thấy đúng khoảnh khắc đã bấm.
- **Một cửa sổ overlay phủ mọi màn hình** khi chạy X11, các màn hình cùng tỷ lệ scale và trình quản lý cửa sổ hỗ trợ `_NET_WM_FULLSCREEN_MONITORS`. Nhờ vậy vùng chọn kéo qua được ranh giới. Các trường hợp khác dùng mỗi màn hình một cửa sổ. Logic nằm ở `src-tauri/src/desktop_span.rs`, dùng chung với khung chọn vùng quay.
- **Vẽ bằng Canvas 2D ở độ phân giải gốc.** Ảnh xuất dùng chung hàm render với màn hình, nên thấy sao lưu vậy. Không thêm thư viện vẽ.
- **Truyền byte thô, không dùng base64 hay file tạm.** Khung hình gửi sang trang là điểm ảnh RGBA, ảnh trả về là PNG. Ảnh chưa lưu không nằm lại trên ổ đĩa.
- **Rust giữ clipboard.** Trên X11, nội dung clipboard chỉ tồn tại khi còn tiến trình sở hữu, nên đối tượng clipboard phải sống cùng app.

## 5. Hợp đồng giao diện

### 5.1. `crates/screenshot`

```rust
pub struct MonitorArea { pub x: i32, pub y: i32, pub width: u32, pub height: u32, pub scale_factor: f64 }
pub struct Frame { pub width: u32, pub height: u32, pub rgba: Vec<u8> }

/// Một Frame cho mỗi MonitorArea, đúng thứ tự. Toạ độ là pixel vật lý.
pub fn capture_monitors(areas: &[MonitorArea]) -> Result<Vec<Frame>, ScreenshotError>;
pub fn encode_png(frame: &Frame) -> Result<Vec<u8>, ScreenshotError>;
pub fn decode_png(bytes: &[u8]) -> Result<Frame, ScreenshotError>;
pub fn copy_to_clipboard(frame: Frame) -> Result<(), ScreenshotError>;
```

| Nền tảng | Cách chụp |
|---|---|
| Linux X11 | `x11rb` `GetImage` trên root window |
| Linux có `WAYLAND_DISPLAY` | Portal Screenshot, cắt theo bố cục logic của các màn hình (`areas` phải gồm mọi màn hình), xóa file tạm của portal |
| Windows | GDI `BitBlt` từ DC của màn hình ảo |
| macOS | `/usr/sbin/screencapture -x -R` theo đơn vị point |

### 5.2. Lệnh Tauri và client TypeScript

| Lệnh | Đầu vào | Kết quả |
|---|---|---|
| `start_screenshot` | – | `void` |
| `get_screenshot_frame` | cửa sổ gọi lệnh | PNG byte thô |
| `show_screenshot_overlay` | – | `void`, hiện cửa sổ overlay sau khi ảnh đã vẽ xong. Không được gọi trong 10 giây thì phiên tự đóng |
| `copy_screenshot` | PNG byte thô | `void`, đóng phiên |
| `save_screenshot` | PNG byte thô, header `x-save-mode: quick \| dialog` | đường dẫn, hoặc `null` nếu hủy hộp thoại (phiên vẫn mở) |
| `cancel_screenshot` | – | `void`, đóng phiên |

Lệnh phụ trợ: `pick_screenshot_directory` (đổi thư mục lưu) và `get_shortcut_issues` (phím tắt không đăng ký được). Lệnh Tauri báo lỗi bằng chuỗi, không phải `Error`.

React chỉ gọi qua `services/screenshot-client.ts`. File này có sẵn dữ liệu giả để chạy web và Playwright.

## 6. Phân công

Claude là kỹ sư chính: chốt hợp đồng, viết phần tích hợp, review và chịu trách nhiệm phần gộp. Codex và agy làm trong git worktree riêng, không sửa thẳng thư mục chính.

| Gói | Người làm | Phạm vi file | Sản phẩm |
|---|---|---|---|
| **A. Lõi chụp ảnh** | Codex | `crates/screenshot/**` | Chụp 4 nền tảng, PNG, clipboard, unit test |
| **B. Trình chú thích** | agy | `apps/desktop/src/features/screenshot/**`, `styles/blocks/screenshot.css`, `e2e/screenshot.spec.ts` | Chọn vùng, công cụ vẽ, undo/redo, xuất PNG, E2E |
| **C. Tích hợp** | Claude | `src-tauri/**`, `crates/shortcuts`, `crates/storage`, `App.tsx`, launcher | Phiên chụp, overlay, phím tắt, tray, `--screenshot`, lưu file |
| **D. Review** | Claude, có review chéo | toàn bộ diff | Danh sách lỗi đã sửa, kết quả kiểm thử |

**Quy tắc**

1. Mỗi gói chỉ sửa file trong phạm vi của mình. Cần đổi hợp đồng thì ghi vào báo cáo, không tự đổi.
2. Không tự thêm dependency.
3. Không ai commit hay push. Kết quả được review dưới dạng diff trước khi đưa vào thư mục chính.
4. Codex review gói B, agy review gói A. Claude kiểm chứng từng nhận xét trước khi sửa.

## 7. Các giai đoạn

- [x] **M0. Nền:** hợp đồng, khung crate, client giả
- [x] **M1. Làm song song:** gói A và B
- [x] **M2. Tích hợp:** chạy trọn luồng trên Linux X11
- [x] **M3. Review chéo và sửa lỗi**
- [x] **M4. Kiểm thử thật** trên màn hình ảo, cập nhật README
- [ ] **M5. Xác nhận trên máy thật** cho Wayland, Windows và macOS. Máy phát triển không kiểm được các nền tảng này

## 8. Tiêu chí nghiệm thu

**Chức năng**

- [x] Kéo chuột chọn vùng cho ra ảnh đúng bằng số pixel đã chọn, kể cả khi scale khác 1
- [x] Ảnh dán từ clipboard giống từng pixel với ảnh lưu file
- [x] Vùng làm mờ không còn pixel gốc trong file xuất ra
- [x] Hủy hộp thoại lưu không làm mất hình đã vẽ
- [x] Bấm `Print` nhiều lần liên tiếp chỉ mở một phiên
- [x] Chụp khi đang quay không làm gián đoạn bản quay
- [x] `Print` bị chiếm thì các phím tắt khác vẫn chạy, và app báo rõ

**Chất lượng**

- [x] Từ lúc bấm phím đến khi overlay hiện: mục tiêu dưới 500 ms với một màn hình 1080p
- [x] Mọi nút có `aria-label`, dùng được bằng bàn phím, đạt quy tắc trong `apps/desktop/AGENTS.md`
- [x] `cargo test --workspace`, lint, build web và E2E đều qua

### Kết quả đo ngày 2026-12-28

App thật trong Xvfb với xfwm4, không có GPU:

| Phép đo (bản release) | 1080p | 4K |
|---|---|---|
| Bấm `Print` đến khi overlay hiện | 277–299 ms | 473–491 ms |
| Riêng bước chụp | 18–38 ms | 60–70 ms |
| `Enter` đến khi overlay đóng | 65 ms | 208 ms |

- Hai màn hình 1920×1080 được giả lập bằng shim cho GTK và xfwm4, không phải hai màn hình vật lý.
- Scale khác 1 mới kiểm qua Playwright (2×) và unit test, chưa có màn hình HiDPI thật.
- Portal Wayland mới kiểm với dịch vụ giả. Phần chụp của Windows và macOS mới biên dịch được, chưa chạy.
- Chưa kiểm bộ gõ tiếng Việt (IBus/Fcitx) trong ô nhập chữ.

## 9. Rủi ro

| Rủi ro | Giảm thiểu |
|---|---|
| Overlay hiện chậm vì phải tạo webview mới | Đã đo, đạt mục tiêu. Nếu chậm trên máy yếu thì tạo sẵn cửa sổ ẩn như HUD |
| Overlay không phủ hết panel trên một số window manager | Dùng fullscreen và always-on-top, thử với xfwm4 |
| Clipboard mất khi thoát app | Giữ đối tượng clipboard suốt vòng đời app; ghi rõ giới hạn này |
| Overlay lỗi và che kín màn hình | `Esc` xử lý từ sớm; đóng phiên nếu ảnh không tải được |
| Backend macOS và Windows chưa được chạy thử | Đánh dấu là chưa kiểm chứng cho tới khi xong M5 |
