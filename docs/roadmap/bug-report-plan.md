# Báo cáo lỗi, cắt video và xuất file nhẹ

Nhánh `feat/bug-report`. Mọi thứ chạy trên máy: không tài khoản, không tải gì lên mạng.

## Tiến độ

| Phần | Trạng thái |
| --- | --- |
| 1. Báo cáo lỗi (Linux, Windows, macOS) | Xong. Windows mới kiểm tra biên dịch, macOS chưa kiểm tra |
| 2. Cắt đầu và cuối video (Linux) | Xong |
| 3. Xuất MP4 hoặc GIF dưới 10 MB (Linux) | Đang làm |

## Trạng thái trước khi sửa (2026-12-30)

- `npm run lint`: qua.
- `npm run build:web`: qua.
- `cargo test --workspace --locked`: 131 qua, 0 lỗi, 11 bỏ qua (cần phiên quay thật).
- `npm run test:e2e:web`: 25 qua.

## Thiết kế

### Phần 1

- Thông tin môi trường được ghi lúc bắt đầu quay vào `recordings.json` trong thư mục cấu hình của app (`crates/storage/src/recording_details.rs`). Không có file nào nằm cạnh video.
- Markdown được tạo ở một nơi duy nhất: `crates/export/src/bug_report.rs`.
- Bản nháp nằm trong bộ nhớ của tiến trình Rust, vì cửa sổ chính bị huỷ sau 30–60 giây ẩn. Tắt app thì mất bản nháp.
- Báo cáo không chứa đường dẫn, tên máy, tên người dùng hay tiêu đề cửa sổ. `recordings.json` có đường dẫn video để tra cứu, nhưng không bao giờ đưa vào báo cáo.

### Phần 2

- `crates/export/src/clip.rs` là giao diện chung (`ClipEditor`). Hệ điều hành nào chưa có thì `clip_editor()` trả về `None` và giao diện ẩn phần cắt.
- `crates/export/src/mp4.rs` chép nguyên các mẫu hình và tiếng sang file mới, bắt đầu từ khung hình chính. Không giải mã, không mã hoá lại.
- File mới được ghi dưới tên ẩn `.part`, xong mới đổi sang tên thật và không bao giờ đè lên file có sẵn. Huỷ, lỗi hoặc thoát app thì xoá file dở.
- Mỗi lúc chỉ chạy một việc. Cửa sổ chính không bị giải phóng khi đang chạy.

## Quyết định tự chọn

- **OS và Display sửa được trong form.** Video cũ để trống hai ô này, người dùng có thể tự điền.
- **Dấu `<` được thêm `\` khi trông giống thẻ HTML**, trừ trong đoạn code. Không làm vậy thì GitHub nuốt mất chữ như `<Button>`.
- **Phần cắt không dùng GStreamer.** `gst-launch-1.0` luôn phát từ đầu file, không cắt theo khoảng được. Muốn dùng phải thêm `gstreamer-rs` cùng gói phát triển của nó. Chép thẳng file MP4 bằng Rust không cần thêm thư viện và biết chính xác điểm cắt thật.
- **Không giấu phần thừa trong file đã cắt.** MP4 cho phép giữ đoạn đầu nhưng dặn trình phát bỏ qua. App không làm vậy, vì đoạn người dùng tưởng đã cắt vẫn nằm trong file.
- **Chỉ cắt được MP4 thường.** File khác trong thư mục (mkv, webm, MP4 phân mảnh) không hiện phần cắt.

## Số đo Phần 2

Video thử 1920 × 1080, 30 fps, mỗi giây một chớp sáng và một tiếng bíp. Độ lệch hình và tiếng của bản gốc là 33,4 ms do cách tạo video thử.

| Video | Chọn | Cắt thật | Dài | Dung lượng | Lệch hình và tiếng (đầu, cuối) |
| --- | --- | --- | --- | --- | --- |
| 10 giây, x264 | 2,4–7,9 | 2,0–7,9 | 5,9 s | 9,85 → 5,92 MB | 33,4 và 33,4 ms |
| 10 giây, NVENC | 2,4–7,9 | 2,0–7,9 | 5,9 s | 6,47 MB | 33,4 và 33,4 ms |
| 10 giây, có khung B | 2,4–7,9 | 2,0–7,93 | 5,93 s | 7,60 → 4,65 MB | 33,4 và 33,4 ms |
| 10 giây, tiếng bắt đầu muộn 0,7 s | 0,2–5,5 | 0–5,5 | 5,5 s | 9,86 → 5,65 MB | 33,4 và 33,4 ms |
| 60 giây, x264 | 13,37–48,2 | 13,0–48,2 | 35,2 s | 60,11 → 35,79 MB | 33,4 và 33,4 ms |
