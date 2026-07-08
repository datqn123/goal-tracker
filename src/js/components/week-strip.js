import { el } from "../core/dom.js";
import { formatDateShort } from "../core/format.js";

function addDays(iso, delta) {
  const [y, m, d] = iso.split("-").map(Number);
  const date = new Date(y, m - 1, d);
  date.setDate(date.getDate() + delta);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

export function renderWeekStrip({ logsByDate, onDayClick }) {
  const today = new Date();
  const todayIso = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}-${String(today.getDate()).padStart(2, "0")}`;
  const days = [];
  for (let i = 6; i >= 0; i--) {
    days.push(addDays(todayIso, -i));
  }

  const list = el("div", { className: "week-strip" });
  for (const date of days) {
    const log = logsByDate[date];
    const shortLabel = formatDateShort(date);
    const node = el("div", {
      className: `week-strip__day${log?.status === "done" ? " week-strip__day--done" : log?.status === "skipped" ? " week-strip__day--skipped" : ""}${date === todayIso ? " week-strip__day--today" : ""}`,
    }, [
      el("span", { className: "week-strip__dot" }),
      el("span", { className: "week-strip__label", text: shortLabel }),
      log?.note ? el("span", { className: "week-strip__note", text: log.note }) : null,
    ]);
    node.addEventListener("click", () => onDayClick(date));
    list.append(node);
  }

  return el("div", { className: "card week-strip-card" }, [
    el("div", { className: "card__title", text: "7 NGÀY GẦN NHẤT" }),
    list,
  ]);
}
