# Collapsed Overlay Running Clock Design

**Goal:** Khi một todo đang được bấm giờ từ overlay, trạng thái thu gọn hiển thị bộ đếm số `HH:MM:SS` thay cho biểu tượng danh sách.

## Phạm vi và tiêu chí hoàn thành

- Khi `active` trỏ tới một todo và người dùng thu gọn overlay, cửa sổ thu gọn có kích thước **80 × 48 logical pixels** và hiển thị thời lượng sống của timer dưới dạng `HH:MM:SS`.
- Giá trị bắt đầu bằng `liveSeconds()` hiện có, gồm thời gian đã ghi trong ngày cộng với segment đang chạy, sau đó tăng mỗi giây.
- Khi không có timer hoạt động, overlay thu gọn vẫn là nút biểu tượng `list-todo` kích thước **48 × 48**, không hiển thị số `00:00:00`.
- Nhấp vào cả biểu tượng lẫn đồng hồ vẫn mở overlay. Kéo trên cả hai vẫn dùng nguyên gesture hiện tại; kéo không được biến thành nhấp mở overlay.
- Khi mở lại overlay, dừng timer, hoàn thành todo hoặc gỡ ghim, hành vi timer hiện có không đổi. Lần thu gọn tiếp theo khi không còn timer hoạt động quay về biểu tượng 48 × 48.

## Không thay đổi dữ liệu

`active` và `liveSeconds()` tiếp tục là trạng thái runtime của overlay. Cờ preference `collapsed` vẫn chỉ được lưu dưới dạng boolean; không lưu trạng thái timer đang chạy, kích thước 80 px, hoặc dữ liệu thời gian mới. Schema SQLite và API todo không thay đổi.

Sau khi khởi động lại, vì timer runtime không được khôi phục bởi tính năng này, preference `collapsed` vẫn khôi phục cửa sổ biểu tượng 48 × 48 như hiện tại.

## Thiết kế

### Frontend

`renderCollapsed()` sẽ rẽ nhánh theo `Boolean(active)`:

- Không chạy: giữ nguyên icon Lucide `list-todo`, title và aria-label hiện tại.
- Đang chạy: thay icon bằng phần tử text có class riêng, nội dung `formatDuration(liveSeconds())`, kèm aria-label mô tả timer đang chạy.

`startTickUi()` sẽ cập nhật đúng một mục tiêu theo trạng thái hiện thời:

- Overlay mở rộng: timer của todo đang hoạt động, như hiện tại.
- Overlay thu gọn: phần tử đồng hồ riêng mới.

Không tạo interval mới khi thu gọn: interval UI đang tồn tại tiếp tục dùng và bị dừng bởi các đường dừng timer hiện có.

`collapseOverlay()` truyền thêm trạng thái `Boolean(active)` cùng lúc với preference `collapsed` cho backend. Giá trị này chỉ phục vụ chọn kích thước cửa sổ cho lần chuyển trạng thái hiện tại.

### Giao diện và kích thước cửa sổ

CSS thêm biến thể running cho root thu gọn và style chữ mono dành cho đồng hồ. Biến thể này có chiều rộng 80 px, căn giữa, giữ chiều cao 48 px và độ mờ/hover hiện có. Kích thước này đủ cho chuỗi 8 ký tự `HH:MM:SS` mà không giảm font xuống mức khó đọc.

Lớp Rust nhận tham số `timer_running` trên lệnh `set_overlay_collapsed`. Hàm chọn kích thước trả về:

| Trạng thái | Kích thước |
| --- | --- |
| Expanded | 360 × 480 |
| Collapsed, không chạy | 48 × 48 |
| Collapsed, đang chạy | 80 × 48 |

Kích thước startup/restore luôn dùng collapsed không-chạy, vì `timer_running` không được lưu. Persist position và cờ `collapsed` không đổi.

### Luồng lỗi

Việc đổi giao diện xảy ra trước, rồi gọi command native như luồng collapse hiện tại. Nếu native resize hoặc lưu preference thất bại, `reportError()` hiện có nhận lỗi; không thêm trạng thái rollback mới.

## Các tệp dự kiến thay đổi

| Tệp | Trách nhiệm |
| --- | --- |
| `src/js/overlay-main.js` | Render đồng hồ/icon, cập nhật text mỗi giây, truyền `timer_running` khi collapse. |
| `src/styles/views.css` | Biến thể thu gọn 80 × 48 và typography cho đồng hồ. |
| `src/js/overlay-timer.js` | Hàm presentation thuần để quyết định text đồng hồ thu gọn, dùng lại `formatDuration`. |
| `src/js/overlay-timer.test.js` | Test-first cho text `HH:MM:SS` khi running và `null` khi không running. |
| `src-tauri/src/commands/todos.rs` | Nhận tham số runtime `timer_running` và chuyển tới overlay module. |
| `src-tauri/src/overlay.rs` | Chọn/apply kích thước 80 × 48 khi collapsed + running và mở rộng unit test Rust. |

## Kiểm thử

1. Viết test Node thất bại cho hàm presentation: timer running ở 3,661 giây tạo `01:01:01`; timer dừng không tạo text đồng hồ.
2. Viết/cập nhật test Rust thất bại cho ba kích thước cửa sổ nêu trên.
3. Triển khai tối thiểu để hai test chuyển xanh, sau đó chạy toàn bộ `npm test` và `cargo test` trong `src-tauri`.
4. Kiểm tra thủ công: chạy todo, thu gọn, quan sát số tăng theo giây; kéo đồng hồ; nhấp mở; dừng timer rồi thu gọn lại để xác nhận icon 48 × 48.

## Ngoài phạm vi

- Không thêm pause/play vào trạng thái thu gọn.
- Không thay đổi cách cộng hoặc lưu thời gian vào database.
- Không khôi phục timer đang chạy qua lần khởi động lại ứng dụng.
