import { invoke } from "./api.js";

export function getReminderSettings() {
  return invoke("get_reminder_settings");
}

export function setReminderSettings(partial) {
  return invoke("set_reminder_settings", { input: partial });
}
