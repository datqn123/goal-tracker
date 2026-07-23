import { formatDuration } from "./core/format.js";

function safeSeconds(value) {
  const seconds = Number(value);
  return Number.isFinite(seconds) && seconds > 0 ? seconds : 0;
}

export function countdownRemainingSeconds(estimatedDurationMinutes, actualSeconds) {
  const targetMinutes = Number(estimatedDurationMinutes);
  if (!Number.isFinite(targetMinutes) || targetMinutes <= 0) return null;
  return Math.max(targetMinutes * 60 - safeSeconds(actualSeconds), 0);
}

/** Seconds to show on the overlay timer for a todo row. */
export function overlayTimerSeconds({
  running,
  liveSeconds,
  todaySeconds,
  estimatedDurationMinutes = null,
}) {
  const actual = running ? safeSeconds(liveSeconds) : safeSeconds(todaySeconds);
  return countdownRemainingSeconds(estimatedDurationMinutes, actual) ?? actual;
}

/** Base seconds when resuming/starting the timer for a todo. */
export function resumeDisplayBaseSec(todaySeconds) {
  return safeSeconds(todaySeconds);
}

/** Text for collapsed overlay clock, or null when not running. */
export function collapsedOverlayClockText({
  running,
  liveSeconds,
  estimatedDurationMinutes = null,
}) {
  if (!running) return null;
  return formatDuration(
    countdownRemainingSeconds(estimatedDurationMinutes, liveSeconds) ?? safeSeconds(liveSeconds),
  );
}
