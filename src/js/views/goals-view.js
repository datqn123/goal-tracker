import { el, clear } from "../core/dom.js";
import { overviewPath, goalsNewPath } from "../core/format.js";
import { navigate } from "../core/router.js";

export function renderGoalsEmpty(container, onCreate) {
  clear(container);
  container.append(
    el("div", { className: "empty-state" }, [
      el("h2", { text: "Chưa có mục tiêu nào" }),
      el("p", { text: "Tạo mục tiêu đầu tiên để bắt đầu theo dõi tiến độ hằng ngày." }),
      el("button", {
        className: "btn btn--primary",
        text: "+ Tạo mục tiêu",
        onClick: onCreate,
      }),
    ]),
  );
}

export function redirectToFirstGoal(goals) {
  if (goals.length > 0) {
    navigate(overviewPath());
    return true;
  }
  return false;
}
