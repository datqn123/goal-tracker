import { el } from "../core/dom.js";

let container = null;
const EXIT_MS = 200;

export function showError(message) {
  show(message, "error");
}

export function showSuccess(message) {
  show(message, "success");
}

function show(message, type) {
  if (!container) {
    container = el("div", { className: "toast-container" });
    document.body.append(container);
  }
  const toast = el("div", { className: `toast toast--${type}`, text: message });
  container.append(toast);
  requestAnimationFrame(() => toast.classList.add("toast--enter"));
  setTimeout(() => {
    toast.classList.remove("toast--enter");
    toast.classList.add("toast--exit");
    setTimeout(() => toast.remove(), EXIT_MS);
  }, 4000);
}
