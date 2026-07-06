const MONTHS_VI = [
  "Tháng 1", "Tháng 2", "Tháng 3", "Tháng 4", "Tháng 5", "Tháng 6",
  "Tháng 7", "Tháng 8", "Tháng 9", "Tháng 10", "Tháng 11", "Tháng 12",
];

const STATUS_LABELS = {
  active: "Đang thực hiện",
  upcoming: "Sắp bắt đầu",
  completed: "Hoàn thành",
};

export function formatMonth(year, month) {
  return `${MONTHS_VI[month - 1]} ${year}`;
}

export function formatDateVi(isoDate) {
  const [y, m, d] = isoDate.split("-").map(Number);
  return `${d}/${m}/${y}`;
}

export function formatDateShort(isoDate) {
  const [, m, d] = isoDate.split("-").map(Number);
  return `${d}/${m}`;
}

export function statusLabel(status) {
  return STATUS_LABELS[status] ?? status;
}

export function todayIso() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function shiftMonth(year, month, delta) {
  let m = month + delta;
  let y = year;
  while (m < 1) { m += 12; y -= 1; }
  while (m > 12) { m -= 12; y += 1; }
  return { year: y, month: m };
}

export function currentYearMonth() {
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1 };
}

export function parseRoute(hash) {
  const path = (hash || "#/overview").replace(/^#/, "") || "/overview";
  const parts = path.split("/").filter(Boolean);

  if (parts[0] === "overview") return { name: "overview" };
  if (parts[0] === "goals" && parts[1] === "new") return { name: "goal-create" };
  if (parts[0] === "goal" && parts[1] && parts[2]) {
    return { name: parts[2], goalId: Number(parts[1]) };
  }
  if (parts[0] === "goals") return { name: "goals" };
  return { name: "overview" };
}

export function overviewPath() { return "#/overview"; }
export function goalTickPath(id) { return `#/goal/${id}/tick`; }
export function goalDashboardPath(id) { return `#/goal/${id}/dashboard`; }
export function goalsNewPath() { return "#/goals/new"; }

export function daysRemainingLabel(days) {
  if (days < 0) return "Đã kết thúc";
  if (days === 0) return "Hôm nay là ngày cuối";
  return `Còn lại ${days} ngày`;
}

export function weekStripBounds() {
  const end = new Date();
  const start = new Date();
  start.setDate(end.getDate() - 6);
  const toIso = (d) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  return { fromDate: toIso(start), toDate: toIso(end) };
}

export function monthBounds(year, month) {
  const start = new Date(year, month - 1, 1);
  const end = new Date(year, month, 0);
  const toIso = (d) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  return { fromDate: toIso(start), toDate: toIso(end) };
}

export function mergeDateRanges(...ranges) {
  const fromDate = ranges.reduce((min, r) => (r.fromDate < min ? r.fromDate : min), ranges[0].fromDate);
  const toDate = ranges.reduce((max, r) => (r.toDate > max ? r.toDate : max), ranges[0].toDate);
  return { fromDate, toDate };
}
