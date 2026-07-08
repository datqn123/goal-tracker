import { el } from "../core/dom.js";
import { displayToIso, isoToDisplay } from "../core/format.js";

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
