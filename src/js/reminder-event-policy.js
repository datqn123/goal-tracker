/**
 * Reminder delivery UX policy for the main window vs alarm window.
 *
 * The `reminder-alarm` window is pre-declared in tauri.conf.json and owns
 * `reminder-fired` / `reminder-updated`. Main keeps only `todos-changed`
 * refresh behavior and must never remount or steal focus for reminder events.
 */

export const REMINDER_ALARM_OWNED_EVENTS = Object.freeze([
  "reminder-fired",
  "reminder-updated",
]);

/** Main window must never force a remount/focus for reminder events. */
export function shouldRemountMainOnReminderEvent(_eventName) {
  return false;
}

/** True when the named event is owned by the alarm window, not main. */
export function isReminderAlarmOwnedEvent(eventName) {
  return REMINDER_ALARM_OWNED_EVENTS.includes(eventName);
}

/**
 * User-facing message for dismiss/snooze command failures.
 * Occurrence stays active so the next scheduler tick can recover.
 * @param {unknown} err
 */
export function formatReminderActionError(err) {
  if (err == null) return "Không thực hiện được thao tác nhắc";
  if (typeof err === "string" && err.trim()) return err.trim();
  const message = err && typeof err === "object" ? err.message : null;
  if (typeof message === "string" && message.trim()) return message.trim();
  return "Không thực hiện được thao tác nhắc";
}
