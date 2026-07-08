import { invoke } from "./api.js";

export async function getGoalReport(goalId, year, month) {
  return invoke("get_goal_report", { goalId, year, month });
}

export async function getReadingOverviewReport() {
  return invoke("get_reading_overview_report");
}

export async function getOverviewReport(year, month) {
  return invoke("get_overview_report", { year, month });
}
