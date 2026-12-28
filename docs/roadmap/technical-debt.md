# Nợ kỹ thuật

Các vấn đề đã biết nhưng chưa xử lý, để dành cho đợt tối ưu hiệu suất. Xong mục nào thì xoá mục đó.
Ghi nhận ngày 2026-12-28, lúc làm mới giao diện.

## Hiệu suất

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Lớp phủ chụp màn hình mở chậm | Bản release: khoảng 290 ms ở 1080p, 480 ms ở 4K | Đo riêng từng bước (chụp, mã hoá PNG, mở webview), rồi giữ sẵn cửa sổ như HUD |
| Mỗi cửa sổ phụ nạp toàn bộ giao diện | Một file JS khoảng 325 kB dùng chung cho launcher, HUD, chọn vùng, xem trước và chụp ảnh | Tách theo surface bằng `import()` trong `App.tsx` |
| Quét lại thiết bị mỗi khi app nhận focus | `use-desktop-state.ts` gọi `get_bootstrap`, rồi `get_capture_targets` và `get_audio_inputs`; giãn cách tối thiểu 1,5 giây | Đo thời gian quét; chỉ quét khi trang Record đang mở, hoặc nghe sự kiện cửa sổ và thiết bị |
| Font kèm bộ chữ không cần | Cyrillic và Greek chiếm khoảng 70 kB trong bộ cài | Chỉ import Latin, Latin mở rộng và tiếng Việt |

## Độ tin cậy của code

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Trạng thái "đang chuẩn bị" suy ra từ câu chữ | `RecorderPanel.tsx` và `HudSurface.tsx` tìm chuỗi `preparing the native capture session` trong `pauseNote` | Thêm trạng thái `preparing` vào `RecorderStatus` ở Rust |
| Hàm tính thời gian viết hai lần | `parseElapsedSeconds` và hàm định dạng có ở cả hai file trên | Gửi số giây từ Rust, dùng chung một hàm định dạng |
| `use-desktop-state.ts` quá lớn | Hơn 1.000 dòng, mỗi thao tác lặp lại cùng một khối `try/catch` | Tách phần nạp dữ liệu, một hàm chung cho các thao tác cập nhật |
| CI không chạy test | `build-installers.yml` chỉ build và phát hành | Thêm bước lint, `cargo test`, Playwright trước khi build |
| Push lên `main` có thể ghi đè bộ cài đã phát hành | Workflow upload với `--clobber` theo version trong repo | Dừng nếu version đã có bản phát hành |

## Trải nghiệm

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Danh sách cửa sổ khó phân biệt khi trùng tên | Danh sách chỉ có tiêu đề; ô Window tự chọn mục đầu tiên | Thêm tên ứng dụng, ưu tiên cửa sổ dùng gần nhất |

## Chưa kiểm chứng trên máy thật

- Wayland (qua portal): quay và chụp.
- Windows và macOS: chụp màn hình; giao diện mới.
- Hai màn hình vật lý (mới thử bằng giả lập).
- Bộ gõ tiếng Việt trong ô chữ của phần chú thích ảnh.
