import { el } from "../core/dom.js";

export function renderGoalTabs({ goalId, activeTab, onSelectTab }) {
  const tabs = el("div", { className: "tabs" });

  const makeTab = (label, tab) => {
    const node = el("div", {
      className: `tab${activeTab === tab ? " tab--active" : ""}`,
      text: label,
    });
    node.addEventListener("click", () => onSelectTab(tab));
    return node;
  };

  tabs.append(
    makeTab("Tick", "tick"),
    makeTab("Báo cáo", "dashboard"),
  );

  return tabs;
}
