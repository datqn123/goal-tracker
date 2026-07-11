# Bug: Overlay collapsed state không kéo icon di chuyển được

## (a) Yêu cầu

Khi overlay todo list ở trạng thái **thu nhỏ (collapsed)** — chỉ hiện icon `list-todo` 48x48px — người dùng **không kéo di chuyển** overlay trên màn hình được.

Muốn: có thể kéo icon collapsed để di chuyển overlay như khi ở trạng thái expanded.

## (b) Files cần đọc

| File | Mục đích |
|------|----------|
| `src/js/overlay-main.js:167-176` | Hàm `beginDragging()` — có guard `event.target.closest("button")` chặn drag trên button |
| `src/js/overlay-main.js:228-241` | Hàm `renderCollapsed()` — **không gắn drag handler nào** |
| `src/styles/views.css:1086-1109` | CSS cho `.todo-overlay--collapsed` và `.todo-overlay__expand` |

## Phân tích

**Expanded state** (line 275): header có `onPointerDown: beginDragging` — hoạt động vì header không phải button, guard `closest("button")` pass qua.

**Collapsed state** (line 231-238): chỉ có 1 button `.todo-overlay__expand` với `onClick`. Không có drag handler. Thậm chí nếu thêm `onPointerDown` vào root div, guard trong `beginDragging` vẫn chặn vì `event.target` là button.

## Hướng fix

2 options:

1. **Mở rộng guard**: Cho phép button ở collapsed state vẫn drag được — check `classList` thay vì chặn toàn bộ `button`
2. **Tách riêng**: Thêm 1 wrapper handle bọc ngoài button để kéo, button chỉ để click expand
