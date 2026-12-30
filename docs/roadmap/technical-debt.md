# Nợ kỹ thuật

Các vấn đề đã biết nhưng chưa xử lý. Xong mục nào thì xoá mục đó.
Ghi nhận ngày 2026-12-28, cập nhật ngày 2026-12-30.

## Hiệu suất

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Thu nhỏ 4K xuống 1080p vẫn chạy trên CPU | Khoảng 50% một nhân, đo riêng pipeline GStreamer | Dùng `cudaconvertscale` khi máy có `libnvrtc` |
| Máy không có NVENC vẫn đổi màu trên CPU | `videoconvert` sang NV12 hoặc I420 cho Vulkan, VAAPI và x264 | Đo trên máy AMD và Intel trước khi sửa |

### Đã đo và quyết định không làm

- **Tách mã theo từng cửa sổ:** lớp phủ chụp ảnh không nhanh hơn (239 và 242 ms), bộ nhớ như cũ. Nếu dùng `React.lazy` thì còn chậm thêm khoảng 300 ms.
- **Giữ sẵn cửa sổ chụp ảnh:** bớt được khoảng 120 ms trong 240 ms, nhưng chiếm thường trực khoảng 55 MB.
- **Giữ sẵn cửa sổ chính và thanh điều khiển khi chạy ngầm:** mở nhanh hơn chút ít nhưng tốn khoảng 155 MB. Giờ chỉ tạo khi cần và giải phóng sau 30–60 giây không dùng.
- **Bỏ font Cyrillic và Greek:** chỉ giảm khoảng 70 kB trong file chạy 11 MB.

## Độ tin cậy của code

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Lỗi gửi sang giao diện chỉ là câu chữ | `microphone-access.ts` tìm câu chữ để biết micro bị chặn | Gửi kèm mã lỗi từ Rust |
| Trạng thái "đang chuẩn bị" suy ra từ câu chữ | `RecorderPanel.tsx` và `HudSurface.tsx` tìm chuỗi `preparing the native capture session` trong `pauseNote` | Thêm trạng thái `preparing` vào `RecorderStatus` ở Rust |
| Hàm tính thời gian viết hai lần | `parseElapsedSeconds` và hàm định dạng có ở cả hai file trên | Gửi số giây từ Rust, dùng chung một hàm định dạng |
| `use-desktop-state.ts` quá lớn | Hơn 1.000 dòng, mỗi thao tác lặp lại cùng một khối `try/catch` | Tách phần nạp dữ liệu, một hàm chung cho các thao tác cập nhật |

## Trải nghiệm

| Vấn đề | Căn cứ | Hướng xử lý |
| --- | --- | --- |
| Chưa tạm dừng được khi quay trên Windows | `WindowsGraphicsCaptureController::pause` luôn báo lỗi, nút trên thanh điều khiển bị mờ | Bỏ khung hình và gói tiếng trong lúc dừng, trừ thời gian dừng khỏi mốc giờ của cả hai luồng |
| **Làm đầu tiên cho 0.1.47:** Windows chưa quay được micro và tiếng hệ thống cùng lúc khi hai thiết bị khác định dạng | `ensure_mix_compatible_foundations` đòi cùng tần số và số kênh; `try_mix_audio_packets` còn chờ đủ gói của cả hai, mà loa im lặng thì không gửi gói | Mở cả hai ở 48 kHz stereo bằng `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM`, trộn theo mốc giờ và chèn khoảng lặng |
| Bộ cài Windows và macOS chưa ký số | CI build với `--no-sign`, nên hệ điều hành cảnh báo nguồn không rõ | Cần chứng chỉ ký của Windows và tài khoản Apple Developer; khoá để trong GitHub Secrets |
| Windows và macOS chưa cắt được video, chưa xuất được MP4 hoặc GIF dưới 10 MB | `clip_editor()` trong `crates/export` chỉ có bản Linux; hai hệ kia ẩn các nút này | Phần cắt (`mp4.rs`) không phụ thuộc hệ điều hành, chỉ cần bật và thử trên máy thật. Phần xuất cần viết bằng Media Foundation và AVFoundation |
| Cắt video chỉ bắt đầu được ở khung hình chính | Không mã hoá lại thì điểm đầu lùi về khung chính gần nhất, tối đa khoảng 1 giây; giao diện có báo trước | Mã hoá lại riêng đoạn đầu cho tới khung chính kế tiếp |
| Giao diện chỉ có tiếng Anh | Chữ viết thẳng trong các component | Gom chữ vào một chỗ rồi thêm tiếng Việt |
| Chưa chọn được vùng qua nhiều màn hình trên Windows, macOS và Wayland | `desktop_span::is_supported` chỉ trả về `true` trên X11 | Windows: thử một cửa sổ phủ màn hình ảo. macOS: mỗi màn hình là một Space riêng, cần cách khác |
| Khi quay vùng chọn từ lớp phủ chụp ảnh, không có khung báo đang quay phần nào | Bản xem trước vùng bị ẩn khi bắt đầu quay để không lọt vào video | Vẽ khung ngay bên ngoài vùng quay |
| Chưa quay được vùng chọn trên Wayland | XWayland không thấy cửa sổ khác; portal chỉ cho chọn màn hình hoặc cửa sổ. Nút Record bị ẩn | Quay cả màn hình qua portal rồi cắt vùng bằng `videocrop` |
| Khung chọn vùng quay che đen màn hình khi tắt compositor (X11) | Cửa sổ trong suốt cần compositor; phần chụp ảnh không bị vì vẽ trên ảnh đã chụp | Vẽ khung chọn trên ảnh chụp sẵn như phần chụp ảnh |
| Danh sách cửa sổ khó phân biệt khi trùng tên | Danh sách chỉ có tiêu đề; ô Window tự chọn mục đầu tiên | Thêm tên ứng dụng, ưu tiên cửa sổ dùng gần nhất |

## Chưa kiểm chứng trên máy thật

- Wayland (qua portal): quay. Chụp đã thử trên GNOME 50.
- Báo cáo lỗi trên Windows và macOS: thông tin hệ điều hành và màn hình, chép báo cáo. Cắt và xuất video quay trên Wayland.
- macOS: chụp màn hình; giao diện mới; quay vùng chọn từ lớp phủ chụp ảnh.
- Windows: nhiều màn hình; micro thật (mới thử bằng card âm thanh ảo). Phần còn lại CI thử trên máy Windows thật bằng `scripts/windows-check.ps1`.
- Hai màn hình vật lý (mới thử bằng giả lập).
- Bộ gõ tiếng Việt trong ô chữ của phần chú thích ảnh.
