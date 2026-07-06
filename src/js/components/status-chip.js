import { el } from "../core/dom.js";
import { statusLabel } from "../core/format.js";

export function renderStatusChip(status) {
  const mod = status === "active" ? "active" : status === "upcoming" ? "upcoming" : "completed";
  return el("span", { className: `chip chip--${mod}`, text: statusLabel(status) });
}
