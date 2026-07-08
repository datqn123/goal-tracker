const STORAGE_KEY = "goal-tracker-theme";

export const THEME_CHANGE_EVENT = "themechange";

export function getTheme() {
  return document.documentElement.getAttribute("data-theme") === "dark" ? "dark" : "light";
}

export function setTheme(theme, { animate = true } = {}) {
  const next = theme === "dark" ? "dark" : "light";
  const root = document.documentElement;
  if (animate) root.classList.add("theme-transition");
  root.setAttribute("data-theme", next);
  localStorage.setItem(STORAGE_KEY, next);
  window.dispatchEvent(new CustomEvent(THEME_CHANGE_EVENT, { detail: { theme: next } }));
  if (animate) window.setTimeout(() => root.classList.remove("theme-transition"), 300);
}

export function initTheme() {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark") {
    setTheme(saved, { animate: false });
    return;
  }
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  setTheme(prefersDark ? "dark" : "light", { animate: false });
}

export function toggleTheme() {
  setTheme(getTheme() === "dark" ? "light" : "dark");
}

export function onThemeChange(handler) {
  window.addEventListener(THEME_CHANGE_EVENT, handler);
  return () => window.removeEventListener(THEME_CHANGE_EVENT, handler);
}
