import { invoke } from "./api.js";

export async function listGoals() {
  return invoke("list_goals");
}

export async function listGoalSummaries() {
  return invoke("list_goal_summaries");
}

export async function listReadingGoalSummaries() {
  const goals = await listGoalSummaries();
  return goals.filter((g) => (g.category ?? "general") === "reading");
}

export async function getGoal(goalId) {
  return invoke("get_goal", { goalId });
}

export async function createGoal(input) {
  return invoke("create_goal", { input });
}

export async function updateGoal(goalId, input) {
  return invoke("update_goal", { goalId, input });
}

export async function deleteGoal(goalId) {
  return invoke("delete_goal", { goalId });
}
