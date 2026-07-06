import { el } from "../core/dom.js";

export function openConfirm({ title, message, confirmLabel = "Xác nhận", onConfirm }) {
  const overlay = el("div", { className: "modal-overlay" });
  const modal = el("div", { className: "modal modal--confirm" }, [
    el("h2", { className: "modal__title", text: title }),
    el("p", { className: "modal__message", text: message }),
    el("div", { className: "modal__actions" }, [
      el("button", {
        className: "btn btn--ghost",
        type: "button",
        text: "Hủy",
        onClick: () => overlay.remove(),
      }),
      el("button", {
        className: "btn btn--primary",
        type: "button",
        text: confirmLabel,
        onClick: () => {
          overlay.remove();
          onConfirm();
        },
      }),
    ]),
  ]);
  overlay.append(modal);
  document.body.append(overlay);
}
