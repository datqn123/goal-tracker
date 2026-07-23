import { el, clear } from "../core/dom.js";
import { isoToDisplay } from "../core/format.js";

export const DISMISS_LABEL = "Tắt";
export const SNOOZE_LABEL = "Nhắc lại sau 5 phút";

export const TERMINAL_STATES = new Set(["dismissed", "suppressed"]);

export function ownerKindLabel(ownerKind) {
  if (ownerKind === "goal") return "Mục tiêu";
  return "Todo";
}

export function isTerminalState(state) {
  return TERMINAL_STATES.has(state);
}

/**
 * Label for snoozed / next-fire countdown (e.g. "Nhắc lại sau 5:00").
 * @param {string | null | undefined} targetIso RFC3339
 * @param {Date} [now]
 */
export function formatSnoozeCountdown(targetIso, now = new Date()) {
  if (!targetIso) return "";
  const target = new Date(targetIso);
  if (Number.isNaN(target.getTime())) return "";
  const ms = target.getTime() - now.getTime();
  if (ms <= 0) return "Sắp nhắc lại";
  const totalSec = Math.ceil(ms / 1000);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `Nhắc lại sau ${m}:${String(s).padStart(2, "0")}`;
}

/**
 * Pure card model for tests and render.
 * @param {object} occurrence reminder event payload (camelCase)
 * @param {Date} [now]
 */
export function buildAlarmCardModel(occurrence, now = new Date()) {
  const nextAt = occurrence.snoozedUntil || occurrence.nextFireAt;
  const countdown =
    occurrence.state === "snoozed" || occurrence.snoozedUntil
      ? formatSnoozeCountdown(nextAt, now)
      : "";
  return {
    occurrenceId: occurrence.occurrenceId,
    typeLabel: ownerKindLabel(occurrence.ownerKind),
    title: occurrence.itemTitle ?? "",
    dueDateLabel: isoToDisplay(occurrence.reminderDate),
    state: occurrence.state,
    countdownLabel: countdown,
    actions: [DISMISS_LABEL, SNOOZE_LABEL],
  };
}

/**
 * Upsert occurrence into list; terminal states are dropped.
 * @param {object[]} list
 * @param {object} payload
 */
export function upsertOccurrence(list, payload) {
  const next = list.filter((item) => item.occurrenceId !== payload.occurrenceId);
  if (isTerminalState(payload.state)) return next;
  next.push({ ...payload });
  next.sort((a, b) => Number(a.occurrenceId) - Number(b.occurrenceId));
  return next;
}

/**
 * Apply reminder-updated: remove dismissed/suppressed; refresh others.
 * @param {object[]} list
 * @param {object} payload
 */
export function applyReminderUpdated(list, payload) {
  return upsertOccurrence(list, payload);
}

/**
 * @param {HTMLElement} root
 * @param {{
 *   occurrences: object[],
 *   now?: Date,
 *   error?: string | null,
 *   onDismiss: (occurrenceId: number) => void | Promise<void>,
 *   onSnooze: (occurrenceId: number) => void | Promise<void>,
 * }} opts
 */
export function renderReminderAlarm(root, opts) {
  const { occurrences, onDismiss, onSnooze, error = null, now = new Date() } = opts;
  clear(root);

  const panel = el("div", { className: "reminder-alarm" }, [
    el("header", { className: "reminder-alarm__header" }, [
      el("h1", { className: "reminder-alarm__title", text: "Nhắc việc" }),
    ]),
  ]);

  if (error) {
    panel.append(
      el("div", {
        className: "reminder-alarm__error",
        role: "alert",
        text: error,
      }),
    );
  }

  if (!occurrences.length) {
    panel.append(
      el("p", {
        className: "reminder-alarm__empty",
        text: "Không có lời nhắc đang hoạt động",
        role: "status",
      }),
    );
    root.append(panel);
    return panel;
  }

  const list = el("div", {
    className: "reminder-alarm__list",
    role: "list",
  });

  for (const occurrence of occurrences) {
    const model = buildAlarmCardModel(occurrence, now);
    const actions = el("div", { className: "reminder-alarm__actions" }, [
      el("button", {
        className: "btn btn--ghost reminder-alarm__dismiss",
        type: "button",
        text: DISMISS_LABEL,
        "aria-label": DISMISS_LABEL,
        onClick: () => onDismiss(model.occurrenceId),
      }),
      el("button", {
        className: "btn btn--primary reminder-alarm__snooze",
        type: "button",
        text: SNOOZE_LABEL,
        "aria-label": SNOOZE_LABEL,
        onClick: () => onSnooze(model.occurrenceId),
      }),
    ]);

    const meta = [
      el("span", { className: "reminder-alarm__type", text: model.typeLabel }),
      el("span", {
        className: "reminder-alarm__due",
        text: `Hạn: ${model.dueDateLabel}`,
      }),
    ];
    if (model.countdownLabel) {
      meta.push(
        el("span", {
          className: "reminder-alarm__countdown",
          text: model.countdownLabel,
          role: "status",
        }),
      );
    }

    list.append(
      el(
        "article",
        {
          className: "reminder-alarm__card",
          role: "listitem",
          "data-occurrence-id": String(model.occurrenceId),
        },
        [
          el("div", { className: "reminder-alarm__meta" }, meta),
          el("h2", { className: "reminder-alarm__item-title", text: model.title }),
          actions,
        ],
      ),
    );
  }

  panel.append(list);
  root.append(panel);
  return panel;
}
