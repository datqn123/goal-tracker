import { el } from "../core/dom.js";

let container = null;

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
  setTimeout(() => toast.remove(), 4000);
}
