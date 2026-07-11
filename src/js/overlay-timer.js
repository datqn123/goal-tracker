/** Seconds to show on the overlay timer for a todo row. */
export function overlayTimerSeconds({ running, liveSeconds, todaySeconds }) {
  if (running) return liveSeconds;
  const logged = Number(todaySeconds);
  return Number.isFinite(logged) && logged > 0 ? logged : 0;
}

/** Base seconds when resuming/starting the timer for a todo. */
export function resumeDisplayBaseSec(todaySeconds) {
  const logged = Number(todaySeconds);
  return Number.isFinite(logged) && logged > 0 ? logged : 0;
}
