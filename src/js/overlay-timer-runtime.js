const FLUSH_INTERVAL_MS = 10_000;

function positiveSeconds(value) {
  const seconds = Number(value);
  return Number.isFinite(seconds) && seconds > 0 ? seconds : 0;
}

function targetSeconds(todo) {
  const minutes = Number(todo?.estimatedDurationMinutes);
  if (!Number.isFinite(minutes) || minutes <= 0) return null;
  return minutes * 60;
}

function createRuntimeInstanceId() {
  const randomUUID = globalThis.crypto?.randomUUID;
  if (typeof randomUUID === "function") return randomUUID.call(globalThis.crypto);
  return `fallback-${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
}

export function createOverlayTimerRuntime({
  now = () => Date.now(),
  schedule = (callback, delay) => setInterval(callback, delay),
  cancel = (handle) => clearInterval(handle),
  persistDelta = async () => {},
  notifyExpired = async () => {},
  onStateChange = () => {},
  onError = () => {},
  flushIntervalMs = FLUSH_INTERVAL_MS,
} = {}) {
  let active = null;
  let lastTerminal = null;
  let generation = 0;
  let schedulerHandle = null;
  let queue = Promise.resolve();
  let operationSequence = 0;
  const instanceId = createRuntimeInstanceId();

  function emit() {
    try {
      onStateChange(getState());
    } catch (error) {
      onError(error);
    }
  }

  function enqueue(operation) {
    const result = queue.then(operation);
    queue = result.catch(() => undefined);
    return result;
  }

  function stopScheduler() {
    if (schedulerHandle != null) {
      cancel(schedulerHandle);
      schedulerHandle = null;
    }
  }

  function sameSession(token) {
    return active != null && active.generation === token;
  }

  function liveActual(session, at = now()) {
    const pendingSeconds = session.pendingPersist?.delta ?? 0;
    if (session.paused || session.finalizing) {
      return session.persistedSeconds + pendingSeconds;
    }
    return session.persistedSeconds + Math.max(Math.floor((at - session.segmentStartedAtMs) / 1000), 0);
  }

  function remainingFor(session, actual = liveActual(session)) {
    return session.targetSeconds == null
      ? null
      : Math.max(session.targetSeconds - actual, 0);
  }

  function getState() {
    if (!active) {
      return lastTerminal
        ? { ...lastTerminal, running: false }
        : { running: false, todoId: null, liveActualSeconds: 0, remainingSeconds: null };
    }
    const actual = liveActual(active);
    return {
      running: !active.finalizing && !active.paused,
      todoId: active.todoId,
      title: active.title,
      targetSeconds: active.targetSeconds,
      liveActualSeconds: actual,
      remainingSeconds: remainingFor(active, actual),
      expired: active.targetSeconds != null && actual >= active.targetSeconds,
      generation: active.generation,
      persistenceError: active.persistenceError ?? null,
    };
  }

  function startScheduler(token) {
    stopScheduler();
    schedulerHandle = schedule(() => {
      if (!sameSession(token) || active.finalizing || active.paused) return;
      return flush("periodic").catch(onError);
    }, flushIntervalMs);
  }

  function beginSession(todo) {
    const persistedSeconds = positiveSeconds(todo?.actualSeconds);
    const target = targetSeconds(todo);
    lastTerminal = null;
    if (target != null && persistedSeconds >= target) {
      lastTerminal = {
        todoId: todo.id,
        title: todo.title,
        targetSeconds: target,
        liveActualSeconds: persistedSeconds,
        remainingSeconds: 0,
        expired: true,
      };
      emit();
      return getState();
    }
    const token = ++generation;
    active = {
      todoId: todo.id,
      title: todo.title ?? "",
      targetSeconds: target,
      persistedSeconds,
      segmentStartedAtMs: now(),
      generation: token,
      finalizing: false,
      paused: false,
      pendingPersist: null,
      persistenceError: null,
      notificationSent: false,
    };
    startScheduler(token);
    emit();
    return getState();
  }

  async function persistCappedDelta(session, token) {
    const at = now();
    let delta = 0;
    if (!session.pendingPersist) {
      const elapsed = Math.max(Math.floor((at - session.segmentStartedAtMs) / 1000), 0);
      const remaining = remainingFor(session, session.persistedSeconds);
      delta = remaining == null ? elapsed : Math.min(elapsed, remaining);
      if (delta > 0) {
        session.pendingPersist = {
          atMs: at,
          delta,
          operationId: `overlay-timer-${instanceId}-${token}-${++operationSequence}`,
        };
      }
    }

    if (session.pendingPersist) {
      const pending = session.pendingPersist;
      delta = pending.delta;
      await persistDelta({
        todoId: session.todoId,
        durationSeconds: pending.delta,
        sessionId: token,
        operationId: pending.operationId,
      });
      session.persistedSeconds += pending.delta;
      session.segmentStartedAtMs = at;
      session.pendingPersist = null;
    }
    return {
      delta,
      expired: session.targetSeconds != null && session.persistedSeconds >= session.targetSeconds,
    };
  }

  async function notifyOnce(session) {
    if (session.notificationSent) return;
    session.notificationSent = true;
    try {
      await notifyExpired({ todoId: session.todoId, title: session.title });
    } catch (error) {
      onError(error);
    }
  }

  async function finishExpiry(session, token) {
    if (!sameSession(token)) return getState();
    stopScheduler();
    active = null;
    lastTerminal = {
      todoId: session.todoId,
      title: session.title,
      targetSeconds: session.targetSeconds,
      liveActualSeconds: session.persistedSeconds,
      remainingSeconds: 0,
      expired: true,
    };
    emit();
    await notifyOnce(session);
    return getState();
  }

  async function runFlush(reason) {
    if (!active || active.finalizing) return getState();
    const session = active;
    const token = session.generation;
    let result;
    try {
      result = await persistCappedDelta(session, token);
    } catch (error) {
      stopScheduler();
      session.paused = true;
      session.persistenceError = error;
      emit();
      throw error;
    }
    if (!sameSession(token)) return getState();
    emit();
    if (result.expired) {
      session.finalizing = true;
      return finishExpiry(session, token);
    }
    return { ...getState(), flushReason: reason };
  }

  async function runFinalize(reason, session, token) {
    if (!sameSession(token)) return getState();
    let result;
    try {
      result = await persistCappedDelta(session, token);
    } catch (error) {
      stopScheduler();
      session.finalizing = false;
      session.paused = true;
      session.persistenceError = error;
      emit();
      throw error;
    }
    if (!sameSession(token)) return getState();
    session.paused = false;
    session.persistenceError = null;
    if (reason === "expiry" || result.expired) return finishExpiry(session, token);
    stopScheduler();
    active = null;
    lastTerminal = {
      todoId: session.todoId,
      title: session.title,
      targetSeconds: session.targetSeconds,
      liveActualSeconds: session.persistedSeconds,
      remainingSeconds: remainingFor(session, session.persistedSeconds),
      expired: false,
      reason,
    };
    emit();
    return getState();
  }

  function flush(reason = "periodic") {
    return enqueue(() => runFlush(reason));
  }

  function finalize(reason = "pause") {
    if (!active) return Promise.resolve(getState());
    const session = active;
    const token = session.generation;
    if (!session.finalizing) {
      session.finalizing = true;
      stopScheduler();
    }
    return enqueue(() => runFinalize(reason, session, token));
  }

  function start(todo) {
    return enqueue(async () => {
      let rebasedTodo = todo;
      if (active) {
        const old = active;
        old.finalizing = true;
        stopScheduler();
        await runFinalize("switch", old, old.generation);
        if (old.todoId === todo?.id) {
          rebasedTodo = {
            ...todo,
            actualSeconds: Math.max(positiveSeconds(todo?.actualSeconds), old.persistedSeconds),
          };
        }
      }
      return beginSession(rebasedTodo);
    });
  }

  function switchTodo(todo) {
    return start(todo);
  }

  function pause() {
    return finalize("pause");
  }

  function tick() {
    if (!active || active.finalizing) return Promise.resolve(getState());
    const state = getState();
    if (state.expired) return finalize("expiry");
    emit();
    return Promise.resolve(state);
  }

  function destroy() {
    stopScheduler();
    active = null;
  }

  return {
    start,
    flush,
    pause,
    switch: switchTodo,
    finalize,
    tick,
    getState,
    destroy,
  };
}
