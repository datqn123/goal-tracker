import { el } from "../core/dom.js";
import { formatMonth, shiftMonth } from "../core/format.js";

export function renderMonthNav({ year, month, onChange }) {
  return el("div", { className: "view-header__nav" }, [
    el("button", {
      className: "btn btn--ghost btn--icon",
      text: "‹",
      onClick: () => onChange(shiftMonth(year, month, -1)),
    }),
    el("span", { className: "view-header__month", text: formatMonth(year, month) }),
    el("button", {
      className: "btn btn--ghost btn--icon",
      text: "›",
      onClick: () => onChange(shiftMonth(year, month, 1)),
    }),
  ]);
}
