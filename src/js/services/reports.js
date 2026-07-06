import { invoke } from "./api.js";

export async function getGoalReport(goalId, year, month) {
  return invoke("get_goal_report", { goalId, year, month });
}

export async function getOverviewReport(year, month) {
  return invoke("get_overview_report", { year, month });
}
