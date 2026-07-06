import { invoke } from "./api.js";

export async function getLogsForMonth(goalId, year, month) {
  return invoke("get_daily_logs", { goalId, year, month });
}

export async function getLogsForRange(goalId, fromDate, toDate) {
  return invoke("get_daily_logs_range", { goalId, fromDate, toDate });
}

export async function upsertLog(input) {
  return invoke("upsert_daily_log", { input });
}

export async function deleteLog(goalId, logDate) {
  return invoke("delete_daily_log", { goalId, logDate });
}
