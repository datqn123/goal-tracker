import { el } from "../core/dom.js";
import { todayIso } from "../core/format.js";

const WEEKDAYS = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

function parseIso(s) {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

function toIso(date) {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function mondayBasedOffset(date) {
  const day = date.getDay();
  return day === 0 ? 6 : day - 1;
}

export function renderCalendarGrid({ year, month, goalStart, goalEnd, logsByDate, onDayClick }) {
  const grid = el("div", { className: "calendar" });

  for (const label of WEEKDAYS) {
    grid.append(el("div", { className: "calendar__weekday", text: label }));
  }

  const monthStart = new Date(year, month - 1, 1);
  const monthEnd = new Date(year, month, 0);
  const rangeStart = parseIso(goalStart);
  const rangeEnd = parseIso(goalEnd);
  const today = todayIso();

  const leading = mondayBasedOffset(monthStart);
  for (let i = 0; i < leading; i++) {
    grid.append(el("div", { className: "calendar__day calendar__day--empty" }));
  }

  for (let day = 1; day <= monthEnd.getDate(); day++) {
    const date = new Date(year, month - 1, day);
    const iso = toIso(date);
    const inRange = date >= rangeStart && date <= rangeEnd;
    const log = logsByDate[iso];
    const classes = ["calendar__day"];

    if (!inRange) classes.push("calendar__day--out-of-range");
    else {
      classes.push("calendar__day--in-range");
      if (log?.status === "done") classes.push("calendar__day--done");
      if (log?.status === "skipped") classes.push("calendar__day--skipped");
    }
    if (iso === today) classes.push("calendar__day--today");

    const cell = el("div", { className: classes.join(" "), "data-date": iso, text: String(day) });
    if (inRange) {
      cell.addEventListener("click", (e) => {
        e.stopPropagation();
        onDayClick(iso, e);
      });
    }
    grid.append(cell);
  }

  return grid;
}
