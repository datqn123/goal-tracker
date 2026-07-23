import { el } from "../core/dom.js";
import { localIsoFromDate } from "../core/format.js";
import { createDateInput, validateDateInput } from "./date-input.js";
import {
  DEFAULT_REMINDER_TIME,
  isValidReminderTime,
  normalizeReminderTime,
} from "./reminder-time.js";

function field(labelText, inputEl, errorMsg = "", { hint = "" } = {}) {
  if (errorMsg) inputEl.classList.add("input--error");
  return el("div", { className: "field" }, [
    el("label", { htmlFor: inputEl.id, text: labelText }),
    inputEl,
    hint ? el("span", { className: "field__hint", text: hint }) : null,
    el("span", { className: "field__error", text: errorMsg }),
  ]);
}

function resolveReminderDefaults(initialValues) {
  if (!initialValues) {
    return { enabled: true, time: DEFAULT_REMINDER_TIME };
  }
  const enabled = initialValues.reminderEnabled === true;
  const normalized = normalizeReminderTime(initialValues.reminderTime);
  const time = isValidReminderTime(normalized) ? normalized : DEFAULT_REMINDER_TIME;
  return { enabled, time };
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

  const { enabled: reminderEnabledDefault, time: reminderTimeDefault } =
    resolveReminderDefaults(initialValues);

  const startInput = createDateInput({ id: "goal-start", valueIso: startIso });
  const endInput = createDateInput({ id: "goal-end", valueIso: endIso });

  const reminderEnabledInput = el("input", {
    type: "checkbox",
    className: "reminder-field__checkbox",
    id: "goal-reminder-enabled",
  });
  reminderEnabledInput.checked = reminderEnabledDefault;

  const reminderTimeInput = el("input", {
    className: "input",
    id: "goal-reminder-time",
    type: "time",
    step: "60",
  });
  reminderTimeInput.value = reminderTimeDefault;

  const titleField = field("Tiêu đề *", titleInput);
  const startField = field("Ngày bắt đầu *", startInput, "", { hint: "Định dạng: DD/MM/YYYY" });
  const endField = field("Ngày kết thúc *", endInput, "", { hint: "Định dạng: DD/MM/YYYY" });
  const targetMinutesField = field(targetMinutesLabel, targetMinutesInput);
  const reminderTimeField = field("Giờ nhắc", reminderTimeInput);

  const reminderEnabledRow = el("label", { className: "reminder-field__toggle" }, [
    reminderEnabledInput,
    el("span", { text: "Bật nhắc nhở" }),
  ]);

  const reminderBlock = el("div", { className: "reminder-field" }, [
    reminderEnabledRow,
    reminderTimeField,
  ]);

  const syncReminderTimeVisibility = () => {
    const on = reminderEnabledInput.checked;
    reminderTimeField.hidden = !on;
    if (!on) {
      const err = reminderTimeField.querySelector(".field__error");
      if (err) err.textContent = "";
      reminderTimeInput.classList.remove("input--error");
    }
  };
  syncReminderTimeVisibility();
  reminderEnabledInput.addEventListener("change", syncReminderTimeVisibility);

  const form = el("form", {}, [
    error ? el("div", { className: "form-error", text: error }) : null,
    titleField,
    field("Mô tả", descInput),
    startField,
    endField,
    showTargetMinutesTotal ? targetMinutesField : null,
    reminderBlock,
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

    const reminderEnabled = reminderEnabledInput.checked;
    const reminderTime = normalizeReminderTime(reminderTimeInput.value);
    if (reminderEnabled) {
      if (!isValidReminderTime(reminderTime)) {
        setFieldError(reminderTimeField, reminderTimeInput, "Giờ nhắc không hợp lệ");
        valid = false;
      } else {
        setFieldError(reminderTimeField, reminderTimeInput, "");
        reminderTimeInput.value = reminderTime;
      }
    } else {
      setFieldError(reminderTimeField, reminderTimeInput, "");
    }

    // Date-range errors already set valid=false — do not submit reminder with bad range.
    if (!valid) return;
    onSubmit({
      title: titleInput.value.trim(),
      description: descInput.value.trim() || null,
      startDate,
      endDate,
      targetMinutesTotal: showTargetMinutesTotal && targetMinutesInput.value !== ""
        ? Number(targetMinutesInput.value)
        : null,
      reminderEnabled,
      reminderTime,
    });
  });

  return form;
}
