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

export function renderHeroProgress({ title, subtitle, percent, done, total, extra }) {
  return el("div", { className: "hero-card" }, [
    el("div", { className: "hero-card__eyebrow", text: title }),
    subtitle ? el("p", { className: "hero-card__subtitle", text: subtitle }) : null,
    el("div", { className: "hero-card__metric-row" }, [
      el("span", { className: "hero-card__percent", text: `${percent}%` }),
      extra ? el("span", { className: "hero-card__extra", text: extra }) : null,
    ]),
    renderProgressBar(percent, { showLabel: false }),
    el("p", { className: "hero-card__meta", text: `Hoàn thành ${done} / ${total} ngày` }),
  ]);
}
