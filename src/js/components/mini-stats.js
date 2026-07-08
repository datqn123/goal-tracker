import { el } from "../core/dom.js";
import { daysRemainingShort } from "../core/format.js";
import { streakTier } from "../core/streak.js";

function statCard(className, icon, value, label) {
  return el("div", { className: `mini-stat ${className}` }, [
    el("span", { className: "mini-stat__icon", text: icon }),
    el("span", { className: "mini-stat__value", text: value }),
    el("span", { className: "mini-stat__label", text: label }),
  ]);
}

export function renderMiniStats({ streak, daysRemaining, weekDone, weekTotal }) {
  const tier = streakTier(streak);
  const streakCard = el("div", { className: `mini-stat mini-stat--streak mini-stat--streak-t${tier}` }, [
    el("span", { className: "mini-stat__icon", text: "🔥" }),
    el("span", { className: "mini-stat__value", text: `${streak} ngày` }),
    el("span", { className: "mini-stat__label", text: "Streak" }),
  ]);

  return el("div", { className: "mini-stats" }, [
    streakCard,
    statCard("", "📅", daysRemainingShort(daysRemaining), "Còn lại"),
    statCard("", "✅", `${weekDone}/${weekTotal}`, "Tuần này"),
  ]);
}
