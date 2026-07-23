export const EXPANDED_SIZE = { width: 360, height: 480 };
export const COLLAPSED_SIZE = { width: 48, height: 48 };

export const OVERLAY_SECTIONS = [
  {
    status: "in_progress",
    label: "Đang làm",
    emptyCopy: "Chọn một việc để bắt đầu nhịp tập trung.",
  },
  {
    status: "todo",
    label: "Việc cần làm",
    emptyCopy: "Danh sách sẵn sàng cho bước tiếp theo của bạn.",
  },
  {
    status: "done",
    label: "Hoàn thành hôm nay",
    emptyCopy: "Mỗi việc hoàn thành sẽ xuất hiện ở đây.",
  },
];

export function groupOverlayTodos(todos) {
  const todosByStatus = new Map(OVERLAY_SECTIONS.map((section) => [section.status, []]));
  for (const todo of todos) todosByStatus.get(todo.status)?.push(todo);
  return OVERLAY_SECTIONS.map((section) => ({
    ...section,
    todos: todosByStatus.get(section.status),
  }));
}
