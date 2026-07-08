import { el } from "../core/dom.js";
import { formatDuration } from "../core/format.js";

export function renderTimerWidget({ initialMinutes = 0 } = {}) {
  let elapsedSeconds = Math.max(0, initialMinutes) * 60;
  let running = false;
  let intervalId = null;

  const display = el("span", {
    className: "timer-widget__display",
    text: formatDuration(elapsedSeconds),
  });

  const startBtn = el("button", {
    className: "btn btn--sm btn--primary timer-widget__toggle",
    type: "button",
    text: "▶ Bắt đầu",
  });

  const resetBtn = el("button", {
    className: "btn btn--sm btn--ghost timer-widget__reset",
    type: "button",
    text: "↺",
    title: "Đặt lại",
  });

  function syncDisplay() {
    display.textContent = formatDuration(elapsedSeconds);
  }

  function setRunning(next) {
    if (next && intervalId) return;
    running = next;
    if (running) {
      startBtn.textContent = "⏸ Tạm dừng";
      startBtn.className = "btn btn--sm btn--ghost timer-widget__toggle";
      intervalId = setInterval(() => {
        elapsedSeconds += 1;
        syncDisplay();
      }, 1000);
    } else {
      startBtn.textContent = "▶ Tiếp tục";
      startBtn.className = "btn btn--sm btn--primary timer-widget__toggle";
      if (intervalId) {
        clearInterval(intervalId);
        intervalId = null;
      }
    }
  }

  startBtn.addEventListener("click", () => {
    if (running) {
      setRunning(false);
      startBtn.textContent = elapsedSeconds > 0 ? "▶ Tiếp tục" : "▶ Bắt đầu";
      startBtn.className = "btn btn--sm btn--primary timer-widget__toggle";
      return;
    }
    setRunning(true);
    startBtn.textContent = "⏸ Tạm dừng";
    startBtn.className = "btn btn--sm btn--ghost timer-widget__toggle";
  });

  resetBtn.addEventListener("click", () => {
    if (intervalId) clearInterval(intervalId);
    intervalId = null;
    running = false;
    elapsedSeconds = 0;
    syncDisplay();
    startBtn.textContent = "▶ Bắt đầu";
    startBtn.className = "btn btn--sm btn--primary timer-widget__toggle";
  });

  const presets = el("div", { className: "timer-widget__presets" });
  for (const mins of [15, 30, 45, 60]) {
    presets.append(el("button", {
      className: "btn btn--sm btn--ghost timer-widget__preset",
      type: "button",
      text: `${mins}p`,
      onClick: () => {
        if (intervalId) clearInterval(intervalId);
        intervalId = null;
        running = false;
        elapsedSeconds = mins * 60;
        syncDisplay();
        startBtn.textContent = "▶ Bắt đầu";
        startBtn.className = "btn btn--sm btn--primary timer-widget__toggle";
      },
    }));
  }

  const root = el("div", { className: "timer-widget" }, [
    el("div", { className: "timer-widget__label", text: "⏱ Thời gian học" }),
    el("div", { className: "timer-widget__row" }, [display, startBtn, resetBtn]),
    presets,
  ]);

  root.getDurationMinutes = () => Math.max(0, Math.round(elapsedSeconds / 60));

  root.stopTimer = () => {
    if (intervalId) clearInterval(intervalId);
    intervalId = null;
    running = false;
  };

  return root;
}
