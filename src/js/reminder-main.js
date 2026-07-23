import { invoke } from "./services/api.js";
import {
  applyReminderUpdated,
  renderReminderAlarm,
  upsertOccurrence,
} from "./components/reminder-alarm.js";
import { formatReminderActionError } from "./reminder-event-policy.js";

const root = document.getElementById("app");
const currentWindow = window.__TAURI__.window.getCurrentWindow();

/** @type {object[]} */
let occurrences = [];
/** @type {string | null} */
let lastError = null;
let renderTimer = null;
/** Reused so resume() can unlock autoplay after the first fire. */
let sharedAudioCtx = null;

function scheduleCountdownTick() {
  if (renderTimer) clearInterval(renderTimer);
  const needsTick = occurrences.some(
    (item) => item.state === "snoozed" || item.snoozedUntil,
  );
  if (!needsTick) {
    renderTimer = null;
    return;
  }
  renderTimer = setInterval(() => {
    paint();
  }, 1000);
}

function paint() {
  renderReminderAlarm(root, {
    occurrences,
    error: lastError,
    onDismiss: handleDismiss,
    onSnooze: handleSnooze,
  });
  scheduleCountdownTick();
}

function setCommandError(err) {
  lastError = formatReminderActionError(err);
  paint();
}

function clearCommandError() {
  lastError = null;
}

async function showAlarmWindow() {
  await currentWindow.show();
}

async function hideIfEmpty() {
  if (occurrences.length > 0) return;
  await currentWindow.hide();
}

function getAudioContext() {
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx) return null;
  if (!sharedAudioCtx || sharedAudioCtx.state === "closed") {
    sharedAudioCtx = new Ctx();
  }
  return sharedAudioCtx;
}

/** Short local tone — no remote audio; resume() unlocks suspended AudioContext. */
async function playAlarmTone() {
  try {
    const ctx = getAudioContext();
    if (!ctx) return;
    if (ctx.state === "suspended") {
      await ctx.resume();
    }
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.value = 880;
    gain.gain.value = 0.0001;
    osc.connect(gain);
    gain.connect(ctx.destination);
    const t0 = ctx.currentTime;
    gain.gain.exponentialRampToValueAtTime(0.12, t0 + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.28);
    osc.start(t0);
    osc.stop(t0 + 0.3);
  } catch (err) {
    console.warn("reminder tone failed", err);
  }
}

async function handleDismiss(occurrenceId) {
  try {
    await invoke("dismiss_reminder", { occurrenceId });
    clearCommandError();
    occurrences = occurrences.filter((item) => item.occurrenceId !== occurrenceId);
    paint();
    await hideIfEmpty();
  } catch (err) {
    console.error(err);
    // Leave occurrence active for the next scheduler tick to recover.
    setCommandError(err);
  }
}

async function handleSnooze(occurrenceId) {
  try {
    const updated = await invoke("snooze_reminder", { occurrenceId });
    const existing = occurrences.find((item) => item.occurrenceId === occurrenceId);
    const itemTitle = existing?.itemTitle ?? "";
    clearCommandError();
    occurrences = upsertOccurrence(occurrences, {
      occurrenceId: updated.id ?? occurrenceId,
      ownerKind: updated.ownerKind,
      ownerId: updated.ownerId,
      reminderDate: updated.reminderDate,
      nextFireAt: updated.nextFireAt,
      state: updated.state,
      snoozedUntil: updated.snoozedUntil,
      itemTitle,
    });
    paint();
  } catch (err) {
    console.error(err);
    // Leave occurrence active for the next scheduler tick to recover.
    setCommandError(err);
  }
}

function onReminderFired(payload, { playTone = true } = {}) {
  clearCommandError();
  occurrences = upsertOccurrence(occurrences, payload);
  paint();
  if (playTone) {
    playAlarmTone();
  }
  showAlarmWindow().catch((err) => {
    console.error(err);
    setCommandError(err);
  });
}

function onReminderUpdated(payload) {
  occurrences = applyReminderUpdated(occurrences, payload);
  paint();
  hideIfEmpty().catch((err) => console.error(err));
}

async function hydrateActiveReminders() {
  const active = await invoke("list_active_reminders");
  if (!Array.isArray(active) || active.length === 0) return;
  for (const payload of active) {
    occurrences = upsertOccurrence(occurrences, payload);
  }
  paint();
  await showAlarmWindow();
  // Soft tone once when recovering a missed early fire / closed window.
  await playAlarmTone();
}

async function boot() {
  paint();
  const { listen } = window.__TAURI__.event;
  await listen("reminder-fired", (event) => {
    onReminderFired(event.payload);
  });
  await listen("reminder-updated", (event) => {
    onReminderUpdated(event.payload);
  });
  // Recover active rows if the runtime fired before listeners attached, or
  // the user closed the alarm window without dismissing.
  try {
    await hydrateActiveReminders();
  } catch (err) {
    console.error(err);
    setCommandError(err);
  }
}

boot().catch((err) => {
  console.error(err);
  root.textContent = err?.message ?? String(err);
});
