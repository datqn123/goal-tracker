# Thiết kế Todo ba trạng thái, bảng dọc

> Đặc tả này thay thế các quyết định về trạng thái Backlog trong
> `2026-07-10-todo-kanban-dashboard-design.md`. Khi có mâu thuẫn, tài liệu này
> là nguồn quyết định duy nhất.

## Mục tiêu

Loại bỏ hoàn toàn trạng thái Backlog khỏi Todo. Mọi task Backlog hiện có được
chuyển sang `todo` (Cần làm), và task tạo mới cũng bắt đầu ở trạng thái này.
Board chỉ hiển thị Cần làm, Đang làm và Xong theo thứ tự dọc; người dùng cuộn
trang theo chiều dọc để xem các lane. Kéo-thả phải lưu đồng thời trạng thái đích
và thứ tự trong lane đó.

## Phạm vi và các điều không làm

- Trạng thái workflow được lưu là `todo | in_progress | done`; `cancelled` vẫn
  chỉ phục vụ xóa mềm và không bao giờ xuất hiện trên board.
- Task Backlog và dữ liệu lịch, ID, ghi chú, ưu tiên, thời gian hoàn thành của
  nó phải được giữ lại khi migrate.
- Task mở lại từ Xong quay về `todo`.
- Không thay đổi cơ chế ưu tiên, lịch, tìm kiếm/lọc, overlay, xóa task hoặc thêm
  thư viện kéo-thả.

## Dữ liệu, migration và thứ tự

SQLite không sửa được `CHECK` constraint của `todos.status` tại chỗ. Hàm phát
hiện migration đọc `sqlite_master.sql` và phải rebuild khi constraint còn chứa
một trong hai literal `'backlog'` hoặc `'open'`; vì vậy database Kanban hiện
tại có Backlog cũng được migrate, không chỉ database đời cũ có Open.

Migration thực hiện trong một transaction (ngoại trừ bật/tắt foreign key theo
quy định SQLite):

1. Tắt `PRAGMA foreign_keys` trước transaction và tạo `todos_next` có constraint
   `('todo', 'in_progress', 'done', 'cancelled')`, default `todo`, cùng các cột
   và index hiện hành.
2. Copy từng task, đổi `backlog` và `open` thành `todo`; những database đời cũ
   thiếu `priority` hoặc `board_sort_order` nhận `medium` và thứ tự mặc định.
3. Xác định lại thứ tự, không giữ giá trị số thô có thể va chạm. Trong lane Cần
   làm, task `todo` có sẵn đứng trước task `backlog`/`open` được migrate; trong
   mỗi nhóm, sắp theo `(board_sort_order, id)`. Đánh lại thứ tự toàn bộ lane
   Cần làm thành `0..n-1`. Các lane Đang làm và Xong cũng được đánh lại số thứ
   tự ổn định theo `(board_sort_order, id)` để mọi lane sau migration có một
   dãy thứ tự xác định.
4. Thay thế bảng, tạo lại index, chạy `PRAGMA foreign_key_check` trước commit;
   nếu có vi phạm thì rollback và trả lỗi. Sau commit bật lại `foreign_keys` và
   kiểm tra `foreign_key_check` lần nữa như một hậu điều kiện.

Database mới tạo trực tiếp schema và default mới. `insert`, `reopen_flow`,
`validate_status`, `move_to_status`, truy vấn inbox/board và mọi aggregate
workflow chỉ chấp nhận ba trạng thái hiển thị. `backlog` phải bị từ chối nếu
được gửi tới API di chuyển task.

## Board dọc và kéo-thả

`KANBAN_STATUSES` trở thành `['todo', 'in_progress', 'done']`. Board render ba
lane toàn chiều rộng theo thứ tự Cần làm, Đang làm, Xong. Bỏ board ngang,
`overflow-x`, tab trạng thái di động và style/dot Backlog. Nội dung ứng dụng là
vùng cuộn dọc duy nhất; header của mỗi lane được sticky trong phạm vi lane để
người dùng vẫn biết cột đang xem khi lane có nhiều card. Card tiếp tục xếp dọc
và không có scroll ngang.

Card giữ native payload `text/todo-id`. Khi thả, lane nhận tính vị trí chèn từ
con trỏ, lập danh sách ID hoàn chỉnh cho lane đích và gọi `moveTodo(todoId,
status, orderedTodoIds)`. Với view đang lọc/tìm kiếm, danh sách này phải ghép
thêm card ẩn theo thứ tự đã lưu để không làm mất thứ tự của chúng.

`move_to_status` chạy transaction: đổi trạng thái task, cập nhật thứ tự lane
đích và áp dụng side effect có sẵn. Thả vào Xong ghi `completed_at` và hoàn
thành assignment pending hiện tại nếu có; kéo ra khỏi Xong xóa completion và
áp dụng quy tắc reopen hiện có; kéo giữa Cần làm/Đang làm chỉ đổi workflow và
thứ tự. Lane đích hiển thị trạng thái đang lưu. Sau thành công hoặc lỗi đều tải
lại dữ liệu canonical; trường hợp lỗi còn hiện thông báo lỗi để hoàn nguyên mọi
trạng thái kéo-thả tạm thời.

Ở mọi breakpoint, ba lane vẫn xếp dọc thay vì chuyển thành tabs. Card, metadata
và action không được chồng lấn ở màn hình hẹp; trạng thái drag-over/saving và
tên truy cập được của control hiện hữu vẫn được giữ.

## Blast radius bắt buộc rà soát

- `src-tauri/src/db/schema.rs`: schema mới, detector `open|backlog`, copy dữ
  liệu, renumber ổn định và hai lần `foreign_key_check`.
- `src-tauri/src/db/todos.rs`: `insert`, `reopen_flow`, status validation,
  `list_kanban`, `list_inbox`, sắp xếp và mọi kiểm tra status khác.
- `src-tauri/src/models/todo.rs`, `src-tauri/src/db/todo_overview.rs`, command
  Todo và service frontend: DTO, tổng hợp open-work và contract trạng thái.
- `src/js/components/todo-kanban-state.js`, `todo-kanban.js` và
  `todo-board-view.js`: constant, title lane, tạo task trong lane, kéo-thả và
  xử lý thứ tự card ẩn.
- `src/js/views/todo-dashboard-view.js`: `STATUS_ROWS`, tổng trạng thái mở và
  mọi binding `statusCounts.backlog`.
- `src/styles/views.css`: grid/tab/`overflow-x`, breakpoint, dot Backlog và
  layout dọc/sticky header mới.
- `README.md` và tài liệu Todo: không còn mô tả Backlog; spec Kanban cũ có
  thông báo đã được thay thế để không còn hai nguồn quyết định.

## Kiểm thử và nghiệm thu

Viết hoặc cập nhật test trước khi sửa mã để chứng minh các hợp đồng sau:

- Frontend grouping chỉ có `todo`, `in_progress`, `done` và giữ thứ tự số đã
  lưu.
- Task mới và task reopen có status `todo`; `backlog` bị từ chối khi move.
- Schema có `backlog` trong constraint kích hoạt rebuild; schema `open` vẫn
  migrate được; cả hai map về `todo` và `foreign_key_check` không có vi phạm.
- Gộp order đặt `todo` cũ trước Backlog cũ, dùng `(board_sort_order, id)` làm
  tie-break rồi ra chính xác dãy `0..n-1`.
- Kéo vào/ra Xong giữ nguyên side effect completion/assignment; đổi lane và
  reorder trong lane persist sau khi tải lại.
- Dashboard không còn hàng/field Backlog và tổng việc mở chỉ là Cần làm + Đang
  làm.

Chạy test Node và Rust tập trung trước, sau đó chạy toàn bộ frontend suite,
toàn bộ Rust suite, `cargo fmt --check` và `git diff --check`. Kiểm thử tay:
mở database có Backlog, khởi động để migrate, kiểm tra task cũ nằm sau Cần làm
cũ; tạo task mới; cuộn dọc tới cả ba lane; kéo qua lane, reorder trong lane;
khởi động lại để xác nhận trạng thái/thứ tự; kiểm tra giao diện hẹp không có
overflow ngang hoặc chồng chữ.

## Tiêu chí chấp nhận

1. Backlog không còn trong schema mới, database sau migration, API validation,
   board, dashboard, CSS hay tài liệu Todo.
2. Migrate không tạo collision `board_sort_order`: Cần làm cũ đứng trước
   Backlog cũ và mọi lane có sequence `0..n-1` xác định được.
3. Khóa ngoại assignment vẫn hợp lệ sau rebuild.
4. Task mới và task mở lại luôn vào Cần làm.
5. Ba lane chỉ cuộn theo chiều dọc; kéo-thả giữa hoặc trong lane lưu được
   trạng thái và thứ tự sau khi khởi động lại.
