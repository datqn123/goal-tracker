import { el } from "../core/dom.js";
import { openModal, closeModal } from "./modal.js";

export function openConfirm({ title, message, confirmLabel = "Xác nhận", onConfirm }) {
  openModal(title, el("div", {}, [
    el("p", { className: "modal__message", text: message }),
    el("div", { className: "modal__actions" }, [
      el("button", {
        className: "btn btn--ghost",
        type: "button",
        text: "Hủy",
        onClick: () => closeModal(),
      }),
      el("button", {
        className: "btn btn--primary",
        type: "button",
        text: confirmLabel,
        onClick: () => {
          closeModal();
          onConfirm();
        },
      }),
    ]),
  ]));
}
