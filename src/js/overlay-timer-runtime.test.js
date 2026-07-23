import test from "node:test";
import assert from "node:assert/strict";
import { createOverlayTimerRuntime } from "./overlay-timer-runtime.js";

function harness(options = {}) {
  let clock = 0;
  const scheduled = [];
  const persisted = [];
  const notifications = [];
  const errors = [];
  const notifyExpired = options.notifyExpired ?? (async (value) => notifications.push(value));
  const persistDelta = options.persistDelta ?? (async (value) => persisted.push(value));
  const runtime = createOverlayTimerRuntime({
    now: () => clock,
    schedule: (callback) => {
      scheduled.push(callback);
      return scheduled.length - 1;
    },
    cancel: () => {},
    persistDelta,
    notifyExpired,
    onError: (error) => errors.push(error),
  });
  return {
    runtime,
    persisted,
    notifications,
    errors,
    advance(seconds) {
      clock += seconds * 1000;
    },
    fire(index = 0) {
      return scheduled[index]?.();
    },
  };
}

test("periodic flush keeps a session running and caps the terminal flush", async () => {
  const h = harness();
  await h.runtime.start({ id: 1, title: "Focus", actualSeconds: 0, estimatedDurationMinutes: 1 });
  h.advance(10);
  await h.fire(0);
  assert.equal(h.runtime.getState().running, true);
  assert.deepEqual(h.persisted.map((item) => item.durationSeconds), [10]);

  h.advance(60);
  await h.runtime.tick();
  assert.equal(h.runtime.getState().running, false);
  assert.deepEqual(h.persisted.map((item) => item.durationSeconds), [10, 50]);
  assert.equal(h.notifications.length, 1);
});

test("expiry notification is exactly once even after repeated ticks and notifier failure", async () => {
  let notifyCalls = 0;
  const h = harness({
    notifyExpired: async () => {
      notifyCalls += 1;
      throw new Error("notification unavailable");
    },
  });
  await h.runtime.start({ id: 2, title: "Fail", actualSeconds: 0, estimatedDurationMinutes: 1 });
  h.advance(61);
  await h.runtime.tick();
  await h.runtime.tick();
  assert.equal(notifyCalls, 1);
  assert.equal(h.errors.length, 1);
});

test("a stale scheduled callback cannot affect a switched session", async () => {
  const h = harness();
  await h.runtime.start({ id: 1, title: "Old", actualSeconds: 0, estimatedDurationMinutes: 1 });
  const oldCallback = h.fire;
  await h.runtime.switch({ id: 2, title: "New", actualSeconds: 0, estimatedDurationMinutes: 1 });
  h.advance(30);
  await oldCallback(0);
  await h.runtime.flush();
  assert.equal(h.persisted.at(-1)?.todoId, 2);
});

test("reopening an already-expired todo does not notify or start a session", async () => {
  const h = harness();
  await h.runtime.start({ id: 3, title: "Expired", actualSeconds: 60, estimatedDurationMinutes: 1 });
  assert.equal(h.runtime.getState().running, false);
  assert.equal(h.runtime.getState().remainingSeconds, 0);
  assert.equal(h.notifications.length, 0);
});

test("todos without duration keep count-up behavior", async () => {
  const h = harness();
  await h.runtime.start({ id: 4, title: "Count up", actualSeconds: 10 });
  h.advance(5);
  await h.runtime.flush();
  assert.equal(h.runtime.getState().running, true);
  assert.equal(h.persisted[0].durationSeconds, 5);
  assert.equal(h.notifications.length, 0);
});

test("terminal pause and complete paths cap duration-mode logging at the target", async () => {
  for (const reason of ["pause", "complete"]) {
    const h = harness();
    await h.runtime.start({ id: reason, title: reason, actualSeconds: 0, estimatedDurationMinutes: 1 });
    h.advance(90);
    await h.runtime.finalize(reason);
    assert.deepEqual(h.persisted.map((item) => item.durationSeconds), [60]);
    assert.equal(h.runtime.getState().running, false);
    assert.equal(h.notifications.length, 1);
  }
});

test("switch and visibility flush paths also cap at the target", async () => {
  const switched = harness();
  await switched.runtime.start({ id: 1, title: "Old", actualSeconds: 0, estimatedDurationMinutes: 1 });
  switched.advance(90);
  await switched.runtime.switch({ id: 2, title: "New", actualSeconds: 0 });
  assert.equal(switched.persisted[0].durationSeconds, 60);

  const visible = harness();
  await visible.runtime.start({ id: 3, title: "Visible", actualSeconds: 0, estimatedDurationMinutes: 1 });
  visible.advance(90);
  await visible.runtime.flush("visibility");
  assert.equal(visible.persisted[0].durationSeconds, 60);
  assert.equal(visible.runtime.getState().running, false);
});

test("a failed terminal flush can retry the same operation without wedging the runtime", async () => {
  let shouldFail = true;
  const attempts = [];
  const h = harness({
    persistDelta: async (value) => {
      attempts.push(value);
      if (shouldFail) {
        shouldFail = false;
        throw new Error("transport failed");
      }
      h.persisted.push(value);
    },
  });
  await h.runtime.start({ id: 5, title: "Retry", actualSeconds: 0, estimatedDurationMinutes: 1 });
  h.advance(10);
  await assert.rejects(h.runtime.pause(), /transport failed/);
  assert.equal(h.runtime.getState().running, false);

  await h.runtime.start({ id: 5, title: "Retry", actualSeconds: 0, estimatedDurationMinutes: 1 });
  assert.equal(h.runtime.getState().running, true);
  assert.equal(attempts.length, 2);
  assert.equal(attempts[0].operationId, attempts[1].operationId);
  assert.deepEqual(h.persisted.map((item) => item.durationSeconds), [10]);

  h.advance(60);
  await h.runtime.pause();
  assert.deepEqual(h.persisted.map((item) => item.durationSeconds), [10, 50]);
});
