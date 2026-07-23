import { el } from "../core/dom.js";
import { dayBreakdownLabel } from "../core/format.js";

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

const PROGRESS_HINT = "Cả khoảng mục tiêu";

export function renderHeroProgress({
  title,
  subtitle,
  percent,
  done,
  total,
  extra,
  hint = PROGRESS_HINT,
  meta,
  dayBreakdown,
}) {
  const metaText = meta === undefined ? `Hoàn thành ${done} / ${total} ngày` : meta;
  return el("div", { className: "hero-card" }, [
    el("div", { className: "hero-card__eyebrow", text: title }),
    subtitle ? el("p", { className: "hero-card__subtitle", text: subtitle }) : null,
    hint ? el("p", { className: "hero-card__hint", text: hint }) : null,
    el("div", { className: "hero-card__metric-row" }, [
      el("span", { className: "hero-card__percent", text: `${percent}%` }),
      extra ? el("span", { className: "hero-card__extra", text: extra }) : null,
    ]),
    renderProgressBar(percent, { showLabel: false }),
    metaText ? el("p", { className: "hero-card__meta", text: metaText }) : null,
    dayBreakdown
      ? el("p", {
          className: "hero-card__breakdown",
          text: dayBreakdownLabel(dayBreakdown),
        })
      : null,
  ]);
}

export function updateHeroProgress(heroEl, { subtitle, percent, done, total, extra, meta, dayBreakdown }) {
  const subtitleEl = heroEl.querySelector(".hero-card__subtitle");
  if (subtitleEl && subtitle != null) subtitleEl.textContent = subtitle;

  const percentEl = heroEl.querySelector(".hero-card__percent");
  if (percentEl) percentEl.textContent = `${percent}%`;

  const extraEl = heroEl.querySelector(".hero-card__extra");
  if (extraEl && extra != null) extraEl.textContent = extra;

  const fillEl = heroEl.querySelector(".progress__fill");
  if (fillEl) fillEl.style.width = `${Math.min(100, Math.max(0, percent))}%`;

  const metaEl = heroEl.querySelector(".hero-card__meta");
  if (metaEl) metaEl.textContent = meta ?? `Hoàn thành ${done} / ${total} ngày`;

  let breakdownEl = heroEl.querySelector(".hero-card__breakdown");
  if (dayBreakdown) {
    const text = dayBreakdownLabel(dayBreakdown);
    if (breakdownEl) {
      breakdownEl.textContent = text;
    } else {
      breakdownEl = el("p", { className: "hero-card__breakdown", text });
      heroEl.append(breakdownEl);
    }
  } else if (breakdownEl) {
    breakdownEl.remove();
  }
}
