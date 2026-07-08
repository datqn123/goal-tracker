import { el } from "../core/dom.js";
import { streakTier } from "../core/streak.js";

export function renderStreakBadge(days, { compact = false, showLabel = true } = {}) {
  const tier = streakTier(days);
  const root = el("span", {
    className: `streak-badge streak-badge--t${tier}${compact ? " streak-badge--compact" : ""}`,
    title: `${days} ngày liên tiếp`,
  }, [
    el("span", { className: "streak-badge__icon", text: "🔥" }),
    el("span", { className: "streak-badge__count", text: String(days) }),
  ]);

  if (showLabel) {
    root.append(el("span", { className: "streak-badge__suffix", text: " ngày" }));
  }

  return root;
}

export function renderStreakHero(days, { title = "STREAK CAO NHẤT", subtitle } = {}) {
  const tier = streakTier(days);
  return el("div", { className: `card card--streak-hero card--streak-tier-${tier}` }, [
    el("div", { className: "card__title", text: title }),
    el("div", { className: "metric-value metric-value--streak", text: String(days) }),
    subtitle
      ? el("div", { className: "metric-sub metric-sub--streak", text: subtitle })
      : null,
  ]);
}
