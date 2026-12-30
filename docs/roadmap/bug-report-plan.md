# Báo cáo lỗi, cắt video và xuất file nhẹ

Làm trên nhánh `feat/bug-report`, đã gộp vào `main`. Mọi thứ chạy trên máy: không tài khoản, không tải gì lên mạng.

## Tiến độ

| Phần | Trạng thái |
| --- | --- |
| 1. Báo cáo lỗi (Linux, Windows, macOS) | Xong. Windows mới kiểm tra biên dịch, macOS chưa kiểm tra |
| 2. Cắt đầu và cuối video (Linux) | Xong |
| 3. Xuất MP4 hoặc GIF dưới 10 MB (Linux) | Xong |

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

### Phần 3

- `ClipEditor::export` trong `crates/export`, bản Linux ở `linux.rs`. GStreamer giải mã và mã hoá trong tiến trình riêng, ưu tiên thấp nhất để không làm chậm việc quay.
- Giới hạn là 10.000.000 byte. App thử lần lượt từng mức, mức sau nhỏ hơn mức trước, và dừng sớm khi file đã vượt giới hạn:
  - MP4: nguyên cỡ 30 fps; nguyên cỡ 15 fps, chất lượng thấp hơn; hai phần ba cỡ, 10 fps.
  - GIF: nguyên cỡ 10 fps; nguyên cỡ 5 fps; hai phần ba cỡ 10 fps; hai phần ba cỡ 5 fps. Mức nào chắc chắn không vừa thì bỏ qua.
- Chất lượng có sàn (`qp-max`), và hình không bị thu xuống dưới 720 dòng. Hết các mức vẫn quá lớn thì báo lỗi kèm độ dài nên chọn, không xuất file mờ.
- Tiếng được giữ nguyên. Chỉ khi nó chiếm hơn 2 MB mới mã hoá lại thành 64 kbps, một kênh, và bù độ trễ của bộ mã hoá.
- Bấm huỷ, gặp lỗi, thoát app hay app bị tắt đột ngột thì tiến trình GStreamer dừng theo. Trừ khi app bị tắt đột ngột, file dở luôn được xoá.

## Thư viện thêm vào

| Tên | Giấy phép | Lý do |
| --- | --- | --- |
| `gif` 0.14, tắt tính năng `color_quant` | MIT hoặc Apache-2.0 | Các gói GStreamer mà app phụ thuộc không tạo được GIF. Chỉ dùng trên Linux; kéo theo `weezl` (cùng giấy phép), vốn đã có trong `Cargo.lock` |

`libc` cũng được khai báo trong `crates/export` cho Linux. Nó đã có sẵn trong dự án.

## Quyết định tự chọn

- **OS và Display sửa được trong form.** Video cũ để trống hai ô này, người dùng có thể tự điền.
- **Dấu `<` được thêm `\` khi trông giống thẻ HTML**, trừ trong đoạn code. Không làm vậy thì GitHub nuốt mất chữ như `<Button>`.
- **Phần cắt không dùng GStreamer.** `gst-launch-1.0` luôn phát từ đầu file, không cắt theo khoảng được. Muốn dùng phải thêm `gstreamer-rs` cùng gói phát triển của nó. Chép thẳng file MP4 bằng Rust không cần thêm thư viện và biết chính xác điểm cắt thật.
- **Không giấu phần thừa trong file đã cắt.** MP4 cho phép giữ đoạn đầu nhưng dặn trình phát bỏ qua. App không làm vậy, vì đoạn người dùng tưởng đã cắt vẫn nằm trong file.
- **GIF chỉ ghi phần hình thay đổi** và bỏ qua nhiễu nhỏ của video nén. Nhờ vậy màn hình đứng yên gần như không tốn dung lượng.
- **File xuất nằm cạnh bản gốc**, tên thêm `-small`. MP4 hiện trong Recent; GIF thì không, vì trang này chỉ liệt kê video, nên có nút mở thư mục.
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

## Số đo Phần 3

Video "trang web" là trang nhiều chữ đang cuộn. Video "nhiễu" là hình nhiễu, gần như không nén được.

| Video | Xuất | Kết quả | Dung lượng | Thời gian |
| --- | --- | --- | --- | --- |
| Trang web, 10 giây, 1080p | MP4 | 1080p | 5,94 → 0,83 MB | 3 s |
| Trang web, 60 giây, 1080p | MP4 | 1080p, 30 fps | 34,29 → 7,15 MB | 7–10 s |
| Trang web, 10 giây, 1080p | GIF | 1080p, 10 fps | 4,46 MB | 3 s |
| Trang web, 60 giây, 1080p | GIF | 720p, 5 fps | 7,06 MB | 29 s |
| Trang web, 10 giây, 4K | MP4 | 4K | 6,15 → 3,42 MB | 8 s |
| Trang web, 10 giây, 4K | GIF | 4K, 5 fps | 9,49 MB | 16 s |
| Nhiễu, 60 giây, 1080p | MP4 | Báo quá lớn, gợi ý khoảng 44 giây | Không tạo file | 17 s |

Lệch hình và tiếng sau khi xuất MP4 bằng đúng bản gốc ở cả đầu và cuối: 33,4 ms với video thử 10 giây (cả video, và đoạn 2,4–7,9) và với đoạn 7,5 giây cắt từ video 60 giây. Với video 60 giây có tiếng 384 kbps phải mã hoá lại, độ lệch tối đa 0,1 ms.

## Đã thử trên app thật

Bản debug trên Ubuntu 26.04 (X11), chạy trong màn hình ảo với thư mục cấu hình riêng, tắt micro:

- Quay 8 giây, thông tin môi trường được ghi vào `recordings.json`.
- Kéo đầu video, lưu bản cắt; xuất GIF của đoạn đã chọn; dùng form báo cáo trong lúc đang xuất.
- Chép báo cáo vào clipboard; đóng rồi mở lại vẫn còn bản nháp; video cũ để trống OS và Display.
- Huỷ giữa lúc xuất: không còn file dở, không còn tiến trình GStreamer, bản gốc giữ nguyên.

Chưa thử: thoát app giữa lúc đang xuất, Wayland, Windows, macOS.
