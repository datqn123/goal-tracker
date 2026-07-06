import { el } from "../core/dom.js";

let container = null;

export function openModal(title, contentNode) {
  closeModal();
  const body = el("div", { className: "modal" }, [
    el("h2", { className: "modal__title", text: title }),
    contentNode,
  ]);
  container = el("div", { className: "modal-overlay" }, [body]);
  container.addEventListener("click", (e) => {
    if (e.target === container) closeModal();
  });
  document.body.append(container);
}

export function closeModal() {
  if (container) {
    container.remove();
    container = null;
  }
}

export function isOpen() {
  return container != null;
}
