import { el } from "../core/dom.js";

export function renderTopbar({ title, subtitle, onSearch, searchPlaceholder }) {
  const search = el("input", {
    className: "input topbar__search",
    type: "search",
    placeholder: searchPlaceholder ?? "Tìm kiếm mục tiêu...",
  });
  if (onSearch) {
    search.addEventListener("input", () => onSearch(search.value.trim().toLowerCase()));
  }

  return el("header", { className: "topbar" }, [
    el("div", { className: "topbar__titles" }, [
      el("h1", { className: "topbar__title", text: title }),
      subtitle ? el("p", { className: "topbar__subtitle", text: subtitle }) : null,
    ]),
    search,
  ]);
}
