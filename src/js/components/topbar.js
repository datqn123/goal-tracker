import { el } from "../core/dom.js";

export function renderTopbar({ title, subtitle, onSearch, searchPlaceholder, actions }) {
  const search = el("input", {
    className: "input topbar__search",
    type: "search",
    placeholder: searchPlaceholder ?? "Tìm kiếm mục tiêu...",
  });
  if (onSearch) {
    search.addEventListener("input", () => onSearch(search.value.trim().toLowerCase()));
  }

  const end = el("div", { className: "topbar__end" }, [
    search,
    Array.isArray(actions) && actions.length
      ? el("div", { className: "topbar__actions" }, actions)
      : null,
  ]);

  return el("header", { className: "topbar" }, [
    el("div", { className: "topbar__titles" }, [
      el("h1", { className: "topbar__title", text: title }),
      subtitle ? el("p", { className: "topbar__subtitle", text: subtitle }) : null,
    ]),
    end,
  ]);
}
