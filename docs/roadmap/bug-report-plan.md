# Báo cáo lỗi, cắt video và xuất file nhẹ

Nhánh `feat/bug-report`. Mọi thứ chạy trên máy: không tài khoản, không tải gì lên mạng.

## Tiến độ

| Phần | Trạng thái |
| --- | --- |
| 1. Báo cáo lỗi (Linux, Windows, macOS) | Xong. Windows mới kiểm tra biên dịch, macOS chưa kiểm tra |
| 2. Cắt đầu và cuối video (Linux) | Đang làm |
| 3. Xuất MP4 hoặc GIF dưới 10 MB (Linux) | Chưa làm |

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

## Quyết định tự chọn

- **OS và Display sửa được trong form.** Video cũ để trống hai ô này, người dùng có thể tự điền.
- **Dấu `<` được thêm `\` khi trông giống thẻ HTML**, trừ trong đoạn code. Không làm vậy thì GitHub nuốt mất chữ như `<Button>`.
