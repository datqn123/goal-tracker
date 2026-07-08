import { el } from "../core/dom.js";
import { getTheme, toggleTheme, onThemeChange } from "../core/theme.js";

export function renderThemeToggle() {
  const btn = el("button", {
    className: "theme-switch",
    type: "button",
    role: "switch",
  });

  const track = el("span", { className: "theme-switch__track" }, [
    el("span", { className: "theme-switch__icon theme-switch__icon--sun", text: "☀️" }),
    el("span", { className: "theme-switch__thumb" }),
    el("span", { className: "theme-switch__icon theme-switch__icon--moon", text: "🌙" }),
  ]);
  btn.append(track);

  const sync = () => {
    const dark = getTheme() === "dark";
    btn.classList.toggle("theme-switch--dark", dark);
    btn.setAttribute("aria-checked", dark ? "true" : "false");
    btn.setAttribute(
      "aria-label",
      dark ? "Giao diện tối đang bật, chuyển sang sáng" : "Giao diện sáng đang bật, chuyển sang tối",
    );
    btn.title = dark ? "Chuyển sang giao diện sáng" : "Chuyển sang giao diện tối";
  };

  btn.addEventListener("click", () => {
    toggleTheme();
  });

  onThemeChange(sync);
  sync();
  return btn;
}
