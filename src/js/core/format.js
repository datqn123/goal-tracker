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

export function isoToDisplay(isoDate) {
  if (!isoDate) return "";
  const [y, m, d] = isoDate.split("-");
  if (!y || !m || !d) return "";
  return `${d.padStart(2, "0")}/${m.padStart(2, "0")}/${y}`;
}

/**
 * Chuẩn hoá input ngày hiển thị.
 *
 * Nhận:
 * - "d/m/yyyy", "dd/mm/yyyy" (bắt buộc có "/")
 * - "ddmmyyyy" (8 chữ số, ví dụ 01012026)
 *
 * Trả về:
 * - { iso: "yyyy-mm-dd", display: "dd/mm/yyyy" } nếu hợp lệ
 * - null nếu không hợp lệ / thiếu dữ liệu
 */
export function normalizeDisplayDate(raw) {
  const s = String(raw ?? "").trim();
  if (!s) return null;

  // Chỉ chấp nhận dạng gõ liền đúng 8 chữ số (vd 01012026),
  // không "lọc số" từ các format khác để tránh nhập mơ hồ như 01-01-2026.
  if (/^\d{8}$/.test(s)) {
    const day = Number(s.slice(0, 2));
    const month = Number(s.slice(2, 4));
    const year = Number(s.slice(4, 8));
    if (!isValidDateParts(year, month, day)) return null;
    const iso = `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
    const display = `${String(day).padStart(2, "0")}/${String(month).padStart(2, "0")}/${year}`;
    return { iso, display };
  }

  const match = s.match(/^(\d{1,2})\/(\d{1,2})\/(\d{4})$/);
  if (!match) return null;
  const day = Number(match[1]);
  const month = Number(match[2]);
  const year = Number(match[3]);
  if (!isValidDateParts(year, month, day)) return null;
  const iso = `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
  const display = `${String(day).padStart(2, "0")}/${String(month).padStart(2, "0")}/${year}`;
  return { iso, display };
}

export function displayToIso(display) {
  return normalizeDisplayDate(display)?.iso ?? null;
}

export function isValidDisplayDate(display) {
  return displayToIso(display) !== null;
}

function isValidDateParts(year, month, day) {
  if (month < 1 || month > 12 || day < 1) return false;
  const date = new Date(year, month - 1, day);
  return date.getFullYear() === year && date.getMonth() === month - 1 && date.getDate() === day;
}

export function localIsoFromDate(date) {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

export function formatDateVi(isoDate) {
  return isoToDisplay(isoDate);
}

export function goalDateRangeLabel(startIso, endIso) {
  if (!startIso || !endIso) return "";
  return `${formatDateVi(startIso)} – ${formatDateVi(endIso)}`;
}

export function dayBreakdownLabel({ done = 0, missed = 0, future = 0 } = {}) {
  return `Hoàn thành ${done} · Bỏ lỡ ${missed} · Còn lại ${future}`;
}

export function formatDateShort(isoDate) {
  const [, m, d] = isoDate.split("-").map(Number);
  return `${d}/${m}`;
}

export function statusLabel(status) {
  return STATUS_LABELS[status] ?? status;
}

export function todayIso() {
  return localIsoFromDate(new Date());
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
  if (parts[0] === "reading" && parts.length === 1) return { name: "reading-board" };
  if (parts[0] === "reading" && parts[1] === "dashboard") return { name: "reading-overview-dashboard" };
  if (parts[0] === "reading" && parts[1] === "new") return { name: "reading-create" };
  if (parts[0] === "reading" && parts[1] === "book" && parts[2] && parts[3]) {
    return { name: `reading-book-${parts[3]}`, goalId: Number(parts[2]) };
  }
  if (parts[0] === "todos" && parts[1] === "dashboard") return { name: "todo-dashboard" };
  if (parts[0] === "todos") return { name: "todo-board" };
  if (parts[0] === "goals" && parts[1] === "new") return { name: "goal-create" };
  if (parts[0] === "goal" && parts[1] && parts[2]) {
    return { name: parts[2], goalId: Number(parts[1]) };
  }
  if (parts[0] === "goals") return { name: "goals" };
  return { name: "overview" };
}

export function overviewPath() { return "#/overview"; }
export function readingBoardPath() { return "#/reading"; }
export function readingDashboardPath() { return "#/reading/dashboard"; }
export function readingNewPath() { return "#/reading/new"; }
export function readingBookTickPath(id) { return `#/reading/book/${id}/tick`; }
export function readingBookDashboardPath(id) { return `#/reading/book/${id}/dashboard`; }
export function goalTickPath(id) { return `#/goal/${id}/tick`; }
export function goalDashboardPath(id) { return `#/goal/${id}/dashboard`; }
export function goalsNewPath() { return "#/goals/new"; }
export function todoBoardPath() { return "#/todos"; }
export function todoDashboardPath() { return "#/todos/dashboard"; }

export function daysRemainingLabel(days) {
  if (days < 0) return "Đã kết thúc";
  if (days === 0) return "Hôm nay là ngày cuối";
  return `Còn lại ${days} ngày`;
}

export function daysRemainingShort(days) {
  if (days < 0) return "0 ngày";
  if (days === 0) return "Hôm nay";
  return `${days} ngày`;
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

export function formatDuration(totalSeconds) {
  const secs = Math.max(0, Math.floor(totalSeconds));
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function countWeekProgress(logsByDate, goalStart, goalEnd) {
  const { fromDate, toDate } = weekStripBounds();
  let done = 0;
  let total = 0;
  const start = new Date(`${fromDate}T12:00:00`);
  const end = new Date(`${toDate}T12:00:00`);
  const cursor = new Date(start);
  while (cursor <= end) {
    const iso = `${cursor.getFullYear()}-${String(cursor.getMonth() + 1).padStart(2, "0")}-${String(cursor.getDate()).padStart(2, "0")}`;
    if (iso >= goalStart && iso <= goalEnd) {
      total += 1;
      if (logsByDate[iso]?.status === "done") done += 1;
    }
    cursor.setDate(cursor.getDate() + 1);
  }
  return { done, total };
}
