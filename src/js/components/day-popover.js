import { el } from "../core/dom.js";
import { formatDateVi } from "../core/format.js";
import { showError } from "./toast.js";

let popoverEl = null;
let outsideHandler = null;
const EXIT_MS = 150;

function removePopover() {
  if (outsideHandler) {
    document.removeEventListener("click", outsideHandler);
    outsideHandler = null;
  }
  if (popoverEl) {
    popoverEl.remove();
    popoverEl = null;
  }
}

export function closeDayPopover() {
  if (!popoverEl) return;
  const node = popoverEl;
  popoverEl = null;
  if (outsideHandler) {
    document.removeEventListener("click", outsideHandler);
    outsideHandler = null;
  }
  node.classList.remove("popover--visible");
  setTimeout(() => node.remove(), EXIT_MS);
}

export function openDayPopover({ date, log, clientX, clientY, onSave, onDelete, showMinutes = false }) {
  closeDayPopover();

  const noteInput = el("textarea", { className: "textarea", placeholder: "Ghi chú (tùy chọn)" });
  if (log?.note) noteInput.value = log.note;

  const minutesInput = showMinutes
    ? el("input", { className: "input", type: "number", min: "0", step: "1", placeholder: "Phút đọc" })
    : null;
  if (minutesInput && log?.durationMinutes) {
    minutesInput.value = String(log.durationMinutes);
  }

  let selectedStatus = log?.status ?? null;

  const setStatus = (status) => {
    selectedStatus = status;
    [doneBtn, skipBtn].forEach((b) => b.classList.remove("btn--primary"));
    if (status === "done") doneBtn.classList.add("btn--primary");
    if (status === "skipped") skipBtn.classList.add("btn--primary");
  };

  const doneBtn = el("button", {
    className: `btn btn--sm btn--ghost${selectedStatus === "done" ? " btn--primary" : ""}`,
    type: "button",
    text: "Hoàn thành",
    onClick: (e) => { e.stopPropagation(); setStatus("done"); },
  });
  const skipBtn = el("button", {
    className: `btn btn--sm btn--ghost${selectedStatus === "skipped" ? " btn--primary" : ""}`,
    type: "button",
    text: "Bỏ qua",
    onClick: (e) => { e.stopPropagation(); setStatus("skipped"); },
  });

  popoverEl = el("div", { className: "popover" }, [
    el("div", { className: "popover__date", text: formatDateVi(date) }),
    el("div", { className: "popover__actions" }, [doneBtn, skipBtn]),
    minutesInput,
    noteInput,
    el("div", { className: "modal__actions" }, [
      log
        ? el("button", {
            className: "btn btn--ghost btn--sm",
            type: "button",
            text: "Xóa",
            onClick: (e) => {
              e.stopPropagation();
              onDelete();
              closeDayPopover();
            },
          })
        : null,
      el("button", {
        className: "btn btn--primary btn--sm",
        type: "button",
        text: "Lưu",
        onClick: (e) => {
          e.stopPropagation();
          if (!selectedStatus) {
            showError("Chọn Hoàn thành hoặc Bỏ qua");
            return;
          }
          onSave({ status: selectedStatus, note: noteInput.value.trim() || null, durationMinutes: minutesInput?.value ? Number(minutesInput.value) : undefined });
          closeDayPopover();
        },
      }),
    ]),
  ]);

  popoverEl.addEventListener("click", (e) => e.stopPropagation());

  const left = Math.min(clientX, window.innerWidth - 300);
  const top = Math.min(clientY, window.innerHeight - 280);
  popoverEl.style.left = `${left}px`;
  popoverEl.style.top = `${top}px`;

  document.body.append(popoverEl);
  requestAnimationFrame(() => popoverEl.classList.add("popover--visible"));

  outsideHandler = (e) => {
    if (popoverEl && !popoverEl.contains(e.target)) closeDayPopover();
  };
  setTimeout(() => document.addEventListener("click", outsideHandler), 0);
}
