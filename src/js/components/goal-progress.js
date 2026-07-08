import { el } from "../core/dom.js";

export function renderProgressBar(percent, { showLabel = true } = {}) {
  const clamped = Math.min(100, Math.max(0, percent));
  const wrap = el("div", { className: "progress" });
  const track = el("div", { className: "progress__track" }, [
    el("div", { className: "progress__fill", style: `width:${clamped}%` }),
  ]);
  wrap.append(track);
  if (showLabel) {
    wrap.append(el("span", { className: "progress__label", text: `${clamped}%` }));
  }
  return wrap;
}

const PROGRESS_HINT = "Tính từ ngày bắt đầu đến hôm nay";

export function renderHeroProgress({ title, subtitle, percent, done, total, extra, hint = PROGRESS_HINT }) {
  return el("div", { className: "hero-card" }, [
    el("div", { className: "hero-card__eyebrow", text: title }),
    subtitle ? el("p", { className: "hero-card__subtitle", text: subtitle }) : null,
    hint ? el("p", { className: "hero-card__hint", text: hint }) : null,
    el("div", { className: "hero-card__metric-row" }, [
      el("span", { className: "hero-card__percent", text: `${percent}%` }),
      extra ? el("span", { className: "hero-card__extra", text: extra }) : null,
    ]),
    renderProgressBar(percent, { showLabel: false }),
    el("p", { className: "hero-card__meta", text: `Hoàn thành ${done} / ${total} ngày` }),
  ]);
}

export function updateHeroProgress(heroEl, { subtitle, percent, done, total, extra }) {
  const subtitleEl = heroEl.querySelector(".hero-card__subtitle");
  if (subtitleEl && subtitle != null) subtitleEl.textContent = subtitle;

  const percentEl = heroEl.querySelector(".hero-card__percent");
  if (percentEl) percentEl.textContent = `${percent}%`;

  const extraEl = heroEl.querySelector(".hero-card__extra");
  if (extraEl && extra != null) extraEl.textContent = extra;

  const fillEl = heroEl.querySelector(".progress__fill");
  if (fillEl) fillEl.style.width = `${Math.min(100, Math.max(0, percent))}%`;

  const metaEl = heroEl.querySelector(".hero-card__meta");
  if (metaEl) metaEl.textContent = `Hoàn thành ${done} / ${total} ngày`;
}
