import { el } from "../core/dom.js";

const UNIT_MINUTES = Object.freeze({ minutes: 1, hours: 60 });
export const MAX_DURATION_MINUTES = Math.floor(Number.MAX_SAFE_INTEGER / 60);

export function durationToMinutes(rawAmount, unit = "minutes") {
  const raw = String(rawAmount ?? "").trim();
  if (!raw) return { minutes: null, error: null };
  if (!/^\d+$/.test(raw)) {
    return { minutes: null, error: "Thời lượng phải là số nguyên dương" };
  }

  const amount = Number(raw);
  const factor = UNIT_MINUTES[unit];
  if (!Number.isSafeInteger(amount) || amount <= 0 || factor == null) {
    return { minutes: null, error: "Thời lượng không hợp lệ" };
  }
  const minutes = amount * factor;
  if (!Number.isSafeInteger(minutes) || minutes <= 0 || minutes > MAX_DURATION_MINUTES) {
    return { minutes: null, error: "Thời lượng quá lớn" };
  }
  return { minutes, error: null };
}

export function createDurationInput({
  idPrefix = "duration",
  label = "Thời lượng dự kiến",
  required = false,
} = {}) {
  const amountInput = el("input", {
    className: "input duration-field__amount",
    id: `${idPrefix}-amount`,
    type: "number",
    min: "1",
    step: "1",
    inputMode: "numeric",
    placeholder: "Ví dụ 30",
  });
  const unitInput = el("select", {
    className: "input duration-field__unit",
    id: `${idPrefix}-unit`,
  }, [
    el("option", { value: "minutes", text: "Phút" }),
    el("option", { value: "hours", text: "Giờ" }),
  ]);
  const error = el("span", { className: "field__error", text: "" });
  const field = el("div", { className: "field duration-field" }, [
    el("label", { className: "field__label", htmlFor: amountInput.id, text: label }),
    el("div", { className: "duration-field__controls" }, [amountInput, unitInput]),
    error,
  ]);

  function readResult() {
    const result = durationToMinutes(amountInput.value, unitInput.value);
    if (required && result.minutes == null && !result.error) {
      return { minutes: null, error: "Vui lòng nhập thời lượng" };
    }
    return result;
  }

  return {
    block: field,
    amountInput,
    unitInput,
    readMinutes() {
      return readResult().minutes;
    },
    validate() {
      const result = readResult();
      error.textContent = result.error ?? "";
      amountInput.classList.toggle("input--error", Boolean(result.error));
      return !result.error;
    },
    reset() {
      amountInput.value = "";
      unitInput.value = "minutes";
      error.textContent = "";
      amountInput.classList.remove("input--error");
    },
  };
}
