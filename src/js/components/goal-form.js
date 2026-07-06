import { el } from "../core/dom.js";

function field(labelText, inputEl, errorMsg = "") {
  if (errorMsg) inputEl.classList.add("input--error");
  return el("div", { className: "field" }, [
    el("label", { htmlFor: inputEl.id, text: labelText }),
    inputEl,
    el("span", { className: "field__error", text: errorMsg }),
  ]);
}

export function renderGoalForm({
  onSubmit,
  onCancel,
  error,
  initialValues = null,
  submitLabel = "Tạo mục tiêu",
}) {
  const titleInput = el("input", { className: "input", id: "goal-title", required: "true" });
  const descInput = el("textarea", { className: "textarea", id: "goal-desc" });
  const startInput = el("input", { className: "input", id: "goal-start", type: "date", required: "true" });
  const endInput = el("input", { className: "input", id: "goal-end", type: "date", required: "true" });

  if (initialValues) {
    titleInput.value = initialValues.title ?? "";
    descInput.value = initialValues.description ?? "";
    startInput.value = initialValues.startDate ?? "";
    endInput.value = initialValues.endDate ?? "";
  } else {
    const today = new Date();
    startInput.value = today.toISOString().slice(0, 10);
    const end = new Date(today);
    end.setMonth(end.getMonth() + 6);
    endInput.value = end.toISOString().slice(0, 10);
  }

  const titleField = field("Tiêu đề *", titleInput);
  const startField = field("Ngày bắt đầu *", startInput);
  const endField = field("Ngày kết thúc *", endInput);

  const form = el("form", {}, [
    error ? el("div", { className: "form-error", text: error }) : null,
    titleField,
    field("Mô tả", descInput),
    startField,
    endField,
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

    if (!startInput.value) {
      setFieldError(startField, startInput, "Chọn ngày bắt đầu");
      valid = false;
    } else setFieldError(startField, startInput, "");

    if (!endInput.value) {
      setFieldError(endField, endInput, "Chọn ngày kết thúc");
      valid = false;
    } else if (endInput.value < startInput.value) {
      setFieldError(endField, endInput, "Phải sau ngày bắt đầu");
      valid = false;
    } else setFieldError(endField, endInput, "");

    if (!valid) return;
    onSubmit({
      title: titleInput.value.trim(),
      description: descInput.value.trim() || null,
      startDate: startInput.value,
      endDate: endInput.value,
    });
  });

  return form;
}
