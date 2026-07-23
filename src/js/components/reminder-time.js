/** Default clock for newly created items with reminders enabled. */
export const DEFAULT_REMINDER_TIME = "09:00";

/**
 * Accepts only zero-padded 24-hour `HH:MM` values from `00:00` through `23:59`.
 * @param {unknown} value
 * @returns {boolean}
 */
export function isValidReminderTime(value) {
  if (typeof value !== "string" || !/^\d{2}:\d{2}$/.test(value)) return false;
  const hour = Number(value.slice(0, 2));
  const minute = Number(value.slice(3, 5));
  return hour >= 0 && hour <= 23 && minute >= 0 && minute <= 59;
}

/**
 * Coerce empty / browser `time` values toward `HH:MM`.
 * Empty → {@link DEFAULT_REMINDER_TIME}. Invalid shapes are returned trimmed for validation to reject.
 * @param {unknown} value
 * @returns {string}
 */
export function normalizeReminderTime(value) {
  if (value == null) return DEFAULT_REMINDER_TIME;
  const trimmed = String(value).trim();
  if (trimmed === "") return DEFAULT_REMINDER_TIME;

  const match = /^(\d{1,2}):(\d{2})(?::\d{2}(?:\.\d+)?)?$/.exec(trimmed);
  if (!match) return trimmed;

  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (!Number.isInteger(hour) || !Number.isInteger(minute)) return trimmed;
  if (hour < 0 || hour > 23 || minute < 0 || minute > 59) return trimmed;

  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}
