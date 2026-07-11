# Bug: Overlay timer bị reset khi bấm chạy lại

## (a) Yêu cầu

Overlay todo: khi dừng timer (pause) và bấm play lại trên cùng 1 todo, thời gian reset về 0 và đếm lại từ đầu. Kiểm tra luôn thời gian có lưu xuống DB không.

## (b) Files & phân tích

### Frontend — `src/js/overlay-main.js`

**`toggleTimer(todoId)` line 141-165:**
- Dừng timer: gọi `flushDelta()` → lưu segment, set `active = null`
- Chạy lại: `active = { todoId, segmentStartedAtMs: Date.now(), displayBaseSec: 0 }` — **displayBaseSec luôn 0**
- Không load total_seconds từ DB khi khởi động lại timer

**`flushDelta()` line 94-107:**
- Tính delta = now - segmentStartedAtMs, gọi `addTodoTime()`
- Thời gian **có được lưu xuống DB** qua backend (`add_todo_time` command → `todo_time_logs::add_duration`)

**`renderExpanded()` line 243-356:**
- Hiển thị timer: `formatDuration(running ? liveSeconds() : 0)` — khi không chạy, hiển thị 0
- Không có chỗ hiển thị total time đã log cho todo

### Backend — `src-tauri/src/db/todo_time_logs.rs`

- `add_duration()` — OK, insert vào DB
- `sum_seconds_range()` — có sẵn hàm tính tổng seconds, nhưng chưa dùng

### Model — `src-tauri/src/models/todo.rs:7-21`

- `struct Todo` không có trường `total_seconds` hoặc `today_seconds`

### Backend query — `src-tauri/src/db/todo_assignments.rs:189-208`

- `list_overlay_todos()` không JOIN `todo_time_logs` để lấy tổng thời gian

## Gốc rễ

1. **displayBaseSec luôn 0**: Không load accumulated time từ DB khi start timer
2. **Todo model thiếu `totalSeconds`**: Không thể trả về thời gian đã log
3. **Khi timer không chạy**: UI hiển thị 0 thay vì tổng thời gian đã log hôm nay

Thời gian **có lưu xuống DB**, nhưng UI không hiển thị đúng.
