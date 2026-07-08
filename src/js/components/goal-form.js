import { el } from "../core/dom.js";
import { localIsoFromDate } from "../core/format.js";
import { createDateInput, validateDateInput } from "./date-input.js";

function field(labelText, inputEl, errorMsg = "", { hint = "" } = {}) {
  if (errorMsg) inputEl.classList.add("input--error");
  return el("div", { className: "field" }, [
    el("label", { htmlFor: inputEl.id, text: labelText }),
    inputEl,
    hint ? el("span", { className: "field__hint", text: hint }) : null,
    el("span", { className: "field__error", text: errorMsg }),
  ]);
}

export function renderGoalForm({
  onSubmit,
  onCancel,
  error,
  initialValues = null,
  submitLabel = "Tạo mục tiêu",
  showTargetMinutesTotal = false,
  targetMinutesLabel = "Mục tiêu tổng (phút)",
}) {
  const titleInput = el("input", { className: "input", id: "goal-title", required: "true" });
  const descInput = el("textarea", { className: "textarea", id: "goal-desc" });
  const targetMinutesInput = el("input", { className: "input", id: "goal-target-minutes", type: "number", min: "0", step: "1" });

  let startIso = "";
  let endIso = "";
  if (initialValues) {
    titleInput.value = initialValues.title ?? "";
    descInput.value = initialValues.description ?? "";
    startIso = initialValues.startDate ?? "";
    endIso = initialValues.endDate ?? "";
    targetMinutesInput.value = initialValues.targetMinutesTotal ?? "";
  } else {
    const today = new Date();
    startIso = localIsoFromDate(today);
    const end = new Date(today);
    end.setMonth(end.getMonth() + 6);
    endIso = localIsoFromDate(end);
  }

  const startInput = createDateInput({ id: "goal-start", valueIso: startIso });
  const endInput = createDateInput({ id: "goal-end", valueIso: endIso });

  const titleField = field("Tiêu đề *", titleInput);
  const startField = field("Ngày bắt đầu *", startInput, "", { hint: "Định dạng: DD/MM/YYYY" });
  const endField = field("Ngày kết thúc *", endInput, "", { hint: "Định dạng: DD/MM/YYYY" });
  const targetMinutesField = field(targetMinutesLabel, targetMinutesInput);

  const form = el("form", {}, [
    error ? el("div", { className: "form-error", text: error }) : null,
    titleField,
    field("Mô tả", descInput),
    startField,
    endField,
    showTargetMinutesTotal ? targetMinutesField : null,
    el("div", { className: "modal__actions" }, [
      el("button", { className: "btn btn--ghost", type: "button", text: "Hủy", onClick: onCancel }),
      el("button", { className: "btn btn--primary", type: "submit", text: submitLabel }),
    ]),
  ]);

  const setFieldError = (fieldEl, inputEl, message) => {
    const err = fieldEl.querySelector(".field__error");
    if (err) err.textContent = message;
    inputEl.classList.toggle("input--error", Boolean(message));
    inputEl.classList.toggle("textarea--error", Boolean(message));
  };

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    let valid = true;

    if (!titleInput.value.trim()) {
      setFieldError(titleField, titleInput, "Tiêu đề không được để trống");
      valid = false;
    } else setFieldError(titleField, titleInput, "");

    const startErr = validateDateInput(startInput, "Ngày bắt đầu");
    if (startErr) {
      setFieldError(startField, startInput, startErr);
      valid = false;
    } else setFieldError(startField, startInput, "");

    const endErr = validateDateInput(endInput, "Ngày kết thúc");
    if (endErr) {
      setFieldError(endField, endInput, endErr);
      valid = false;
    } else setFieldError(endField, endInput, "");

    const startDate = startInput.getIsoValue();
    const endDate = endInput.getIsoValue();
    if (valid && endDate < startDate) {
      setFieldError(endField, endInput, "Phải sau ngày bắt đầu");
      valid = false;
    }

    if (!valid) return;
    onSubmit({
      title: titleInput.value.trim(),
      description: descInput.value.trim() || null,
      startDate,
      endDate,
      targetMinutesTotal: showTargetMinutesTotal && targetMinutesInput.value !== ""
        ? Number(targetMinutesInput.value)
        : null,
    });
  });

  return form;
}
