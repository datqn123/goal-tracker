import { el } from "../core/dom.js";
import { displayToIso, isoToDisplay, normalizeDisplayDate } from "../core/format.js";

function digitsOnly(s) {
  return String(s ?? "").replace(/\D/g, "");
}

function formatDigitsAsDisplayDate(digits) {
  const d = String(digits ?? "").slice(0, 8);
  if (d.length <= 2) return d;
  if (d.length <= 4) return `${d.slice(0, 2)}/${d.slice(2)}`;
  return `${d.slice(0, 2)}/${d.slice(2, 4)}/${d.slice(4)}`;
}

function caretPosFromDigitIndex(digitIndex) {
  const i = Math.max(0, Math.min(8, Number(digitIndex) || 0));
  if (i <= 2) return i;
  if (i <= 4) return i + 1;
  return i + 2;
}

function isManualSlashEntry(value) {
  if (!value.includes("/")) return false;
  const parts = value.split("/");
  // Dạng user tự gõ như 1/1/2026 (segment chưa pad).
  if (parts[0]?.length === 1 || parts[1]?.length === 1) return true;
  // Trailing slash sau ngày/tháng đã pad: 12/, 01/, 01/01/
  if (parts.length === 2 && parts[1] === "" && parts[0]?.length === 2) return true;
  if (parts.length === 3 && parts[2] === "" && parts[0]?.length === 2 && parts[1]?.length === 2) return true;
  return false;
}

export function createDateInput({ id, valueIso = "", placeholder = "DD/MM/YYYY" } = {}) {
  const input = el("input", {
    className: "input input--date",
    id,
    type: "text",
    inputMode: "numeric",
    placeholder,
    autocomplete: "off",
    spellcheck: "false",
  });

  if (valueIso) input.value = isoToDisplay(valueIso);

  let isComposing = false;
  input.addEventListener("compositionstart", () => { isComposing = true; });
  input.addEventListener("compositionend", () => { isComposing = false; });

  input.addEventListener("input", () => {
    if (isComposing) return;

    // Bỏ qua khi user đang gõ dạng có "/" thủ công (vd 1/1/2026).
    // Vẫn tiếp tục format khi đã auto-chèn "/" từ gõ số liền (vd 01/012026 → 01/01/2026).
    if (isManualSlashEntry(input.value)) return;

    const caret = input.selectionStart ?? input.value.length;
    const digitIndex = digitsOnly(input.value.slice(0, caret)).length;

    const digits = digitsOnly(input.value).slice(0, 8);
    const formatted = formatDigitsAsDisplayDate(digits);
    if (formatted === input.value) return;

    input.value = formatted;
    const nextPos = caretPosFromDigitIndex(digitIndex);
    input.setSelectionRange(nextPos, nextPos);
  });

  input.addEventListener("blur", () => {
    const normalized = normalizeDisplayDate(input.value);
    if (normalized) input.value = normalized.display;
  });

  input.getIsoValue = () => displayToIso(input.value.trim());
  input.setIsoValue = (iso) => {
    input.value = iso ? isoToDisplay(iso) : "";
  };

  return input;
}

export function validateDateInput(input, label) {
  const raw = input.value.trim();
  if (!raw) return `${label} không được để trống`;
  if (!displayToIso(raw)) return `${label} không hợp lệ (DD/MM/YYYY)`;
  return "";
}
