import { el } from "../core/dom.js";

let container = null;
const EXIT_MS = 250;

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
  requestAnimationFrame(() => {
    container.classList.add("modal-overlay--visible");
    body.classList.add("modal--visible");
  });
}

export function closeModal() {
  if (!container) return;
  const node = container;
  const body = node.querySelector(".modal");
  node.classList.remove("modal-overlay--visible");
  body?.classList.remove("modal--visible");
  container = null;
  setTimeout(() => node.remove(), EXIT_MS);
}

export function isOpen() {
  return container != null;
}
