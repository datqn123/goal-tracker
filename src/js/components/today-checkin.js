import { el } from "../core/dom.js";
import { formatDateVi, todayIso } from "../core/format.js";
import { showError } from "./toast.js";

export function renderTodayCheckin({ todayLog, onSave }) {
  const noteInput = el("textarea", {
    className: "textarea today-checkin__note",
    placeholder: "Viết cảm nhận hoặc kiến thức mới tại đây...",
  });
  if (todayLog?.note) noteInput.value = todayLog.note;

  let status = todayLog?.status ?? null;
  const doneBtn = el("button", {
    className: `btn btn--sm${status === "done" ? " btn--primary" : " btn--ghost"}`,
    type: "button",
    text: "✓ Hoàn thành",
    onClick: () => { status = "done"; updateBtns(); },
  });
  const skipBtn = el("button", {
    className: `btn btn--sm${status === "skipped" ? " btn--primary" : " btn--ghost"}`,
    type: "button",
    text: "Bỏ qua",
    onClick: () => { status = "skipped"; updateBtns(); },
  });

  function updateBtns() {
    doneBtn.className = `btn btn--sm${status === "done" ? " btn--primary" : " btn--ghost"}`;
    skipBtn.className = `btn btn--sm${status === "skipped" ? " btn--primary" : " btn--ghost"}`;
  }

  const card = el("div", { className: "card today-checkin" }, [
    el("div", { className: "card__title", text: "CHECK-IN HÔM NAY" }),
    el("h3", { className: "today-checkin__question", text: "Bạn đã hoàn thành mục tiêu hôm nay chưa?" }),
    el("p", { className: "today-checkin__date", text: formatDateVi(todayIso()) }),
    el("div", { className: "today-checkin__actions" }, [doneBtn, skipBtn]),
    noteInput,
    el("button", {
      className: "btn btn--primary today-checkin__save",
      type: "button",
      text: "Lưu tiến độ",
      onClick: async () => {
        if (!status) {
          showError("Chọn Hoàn thành hoặc Bỏ qua");
          return;
        }
        await onSave({ status, note: noteInput.value.trim() || null });
      },
    }),
  ]);

  return card;
}
