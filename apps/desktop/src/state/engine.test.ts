import { describe, expect, it, vi } from "vitest";
import type { EngineEvent, ErrorCode, Snapshot } from "../ipc/types";
import { snapshot } from "../test/snapshot";
import { invokeMock, listenMock } from "../test/tauri";
import { currentError } from "../lib/currentError";
import { useEngine } from "./engine";

const flush = () => new Promise((r) => setTimeout(r, 0));

describe("engine store", () => {
  it("never lets an older snapshot overwrite a newer one", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    const pending: ((s: Snapshot) => void)[] = [];
    invokeMock.mockImplementation(
      () => new Promise((resolve) => pending.push(resolve as (s: Snapshot) => void)),
    );

    const stop = useEngine.getState().connect();
    await flush();
    emit({ type: "apiKeyPresenceChanged", data: false });
    await flush();
    expect(pending).toHaveLength(2);

    // The second read answers first, then the first one, late.
    pending[1]!(snapshot((s) => (s.apiKeyPresent = false)));
    await flush();
    pending[0]!(snapshot());
    await flush();
    expect(useEngine.getState().snapshot?.apiKeyPresent).toBe(false);
    stop();
  });

  it("keeps the automatic stop's message until translation is on again", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation(() => Promise.resolve(snapshot()));
    const stop = useEngine.getState().connect();
    await flush();
    useEngine.setState({ lastError: "idle_stopped" });
    emit({ type: "translationEnabledChanged", data: false });
    expect(useEngine.getState().lastError).toBe("idle_stopped");
    emit({ type: "translationEnabledChanged", data: true });
    expect(useEngine.getState().lastError).toBeNull();
    await flush();
    stop();
  });

  it("updates the timer in place, without reading the snapshot", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation(() => Promise.resolve(snapshot()));
    const stop = useEngine.getState().connect();
    await flush();
    const reads = invokeMock.mock.calls.length;
    emit({ type: "translationElapsed", data: 5000 });
    await flush();
    expect(invokeMock.mock.calls.length).toBe(reads);
    expect(useEngine.getState().snapshot?.translationElapsedMs).toBe(5000);
    stop();
  });

  it("updates the recording in place, without reading the snapshot", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation(() => Promise.resolve(snapshot()));
    const stop = useEngine.getState().connect();
    await flush();
    const reads = invokeMock.mock.calls.length;
    emit({ type: "recordingChanged", data: { state: "ready", durationMs: 4000, saving: true } });
    await flush();
    expect(invokeMock.mock.calls.length).toBe(reads);
    expect(useEngine.getState().snapshot?.recording).toEqual({
      state: "ready",
      durationMs: 4000,
      saving: true,
    });
    stop();
  });

  it("applies only answers newer than the last one applied", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    const pending: ((s: Snapshot) => void)[] = [];
    invokeMock.mockImplementation(
      () => new Promise((resolve) => pending.push(resolve as (s: Snapshot) => void)),
    );
    const stop = useEngine.getState().connect();
    await flush();
    emit({ type: "devicesChanged" });
    await flush();
    emit({ type: "devicesChanged" });
    await flush();
    expect(pending).toHaveLength(3);

    // Read 2 answers, then 1 (late, dropped), then 3 (newer, applied).
    pending[1]!(snapshot((s) => (s.droppedEvents = 2)));
    await flush();
    pending[0]!(snapshot((s) => (s.droppedEvents = 1)));
    await flush();
    expect(useEngine.getState().snapshot?.droppedEvents).toBe(2);
    pending[2]!(snapshot((s) => (s.droppedEvents = 3)));
    await flush();
    expect(useEngine.getState().snapshot?.droppedEvents).toBe(3);
    stop();
  });

  it("never moves the timer back while translation stays on", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    let elapsed = 4000;
    invokeMock.mockImplementation(() =>
      Promise.resolve(
        snapshot((s) => {
          s.translationEnabled = true;
          s.translationElapsedMs = elapsed;
        }),
      ),
    );
    const stop = useEngine.getState().connect();
    await flush();
    emit({ type: "translationElapsed", data: 6000 });
    emit({ type: "translationElapsed", data: 5000 });
    expect(useEngine.getState().snapshot?.translationElapsedMs).toBe(6000);
    // An older snapshot read does not move it back either.
    emit({ type: "devicesChanged" });
    await flush();
    expect(useEngine.getState().snapshot?.translationElapsedMs).toBe(6000);
    // Switched off and on: it starts again from zero.
    elapsed = 0;
    emit({ type: "translationEnabledChanged", data: true });
    await flush();
    expect(useEngine.getState().snapshot?.translationElapsedMs).toBe(0);
    stop();
  });

  it("forgets the last error once the engine recovers", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    invokeMock.mockImplementation(() => Promise.resolve(snapshot()));
    const stop = useEngine.getState().connect();
    await flush();
    emit({ type: "error", data: { direction: "outbound", code: "network" } });
    expect(useEngine.getState().lastError).toBe("network");
    // Told by the snapshot: it does not take the place of another error.
    emit({ type: "error", data: { direction: null, code: "usage_invalid" } });
    expect(useEngine.getState().lastError).toBe("network");
    emit({
      type: "stateChanged",
      data: { direction: "outbound", state: { name: "streaming", blockCause: null } },
    });
    expect(useEngine.getState().lastError).toBeNull();
    emit({ type: "error", data: { direction: null, code: "api_key_rejected" } });
    emit({ type: "apiKeyPresenceChanged", data: true });
    expect(useEngine.getState().lastError).toBeNull();
    // A new key does not lift an error that has nothing to do with keys.
    emit({ type: "error", data: { direction: "outbound", code: "network" } });
    emit({ type: "apiKeyPresenceChanged", data: true });
    expect(useEngine.getState().lastError).toBe("network");
    emit({ type: "keyInUseChanged" });
    expect(useEngine.getState().lastError).toBe("network");
    // Another key in use (same presence) lifts a quota or rejected key.
    emit({ type: "error", data: { direction: "outbound", code: "quota_exceeded" } });
    emit({ type: "keyInUseChanged" });
    expect(useEngine.getState().lastError).toBeNull();
    emit({ type: "error", data: { direction: "outbound", code: "device_not_found" } });
    emit({ type: "modeChanged", data: "tryVoice" });
    expect(useEngine.getState().lastError).toBeNull();
    stop();
  });

  it("drops a device error once the engine no longer tells it, and in a call for me alone", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    let failing: ErrorCode | null = "device_lost";
    invokeMock.mockImplementation(() =>
      Promise.resolve(
        snapshot((s) => {
          s.translationEnabled = true;
          s.assembly.voice = null;
          s.inbound.lastError = failing;
        }),
      ),
    );
    const stop = useEngine.getState().connect();
    emit({ type: "error", data: { direction: "inbound", code: "device_lost" } });
    await flush();
    expect(useEngine.getState().lastError).toBe("device_lost");
    // Speech translated, and still no headphones.
    emit({
      type: "stateChanged",
      data: { direction: "inbound", state: { name: "streaming", blockCause: null } },
    });
    expect(useEngine.getState().lastError).toBe("device_lost");
    failing = null;
    emit({ type: "devicesChanged" });
    await flush();
    expect(useEngine.getState().lastError).toBeNull();
    // No outbound session here: the inbound one tells it goes well again.
    emit({ type: "error", data: { direction: "inbound", code: "network" } });
    emit({
      type: "stateChanged",
      data: { direction: "inbound", state: { name: "streaming", blockCause: null } },
    });
    expect(useEngine.getState().lastError).toBeNull();
    stop();
  });

  it("drops a device error once another device is chosen, while stopped", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    let inUse: Partial<Snapshot> = {};
    invokeMock.mockImplementation(() =>
      Promise.resolve(snapshot((s) => void Object.assign(s, inUse))),
    );
    const stop = useEngine.getState().connect();
    await flush();
    const { settings } = snapshot();
    const fail = (code: ErrorCode) =>
      emit({ type: "error", data: { direction: "outbound", code } });
    const choose = (microphone: string | null) =>
      emit({ type: "settingsChanged", data: { ...settings, microphone } });

    fail("device_not_found");
    choose(settings.microphone);
    expect(useEngine.getState().lastError).toBe("device_not_found");
    choose("another");
    expect(useEngine.getState().lastError).toBeNull();
    // No choice of microphone brings the cable back.
    fail("virtual_mic_missing");
    choose("another");
    expect(useEngine.getState().lastError).toBe("virtual_mic_missing");
    // In use: the engine would not tell the same error again.
    for (inUse of [{ translationEnabled: true }, { mode: "tryVoice" }] as Partial<Snapshot>[]) {
      fail("device_not_found");
      await flush();
      choose("another");
      expect(useEngine.getState().lastError).toBe("device_not_found");
    }
    useEngine.getState().setError(null);
    stop();
  });

  it("keeps a missing application through streaming, and tells it anew", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    let appMissing = true;
    invokeMock.mockImplementation(() =>
      Promise.resolve(
        snapshot((s) => {
          s.mode = "listen";
          s.translationEnabled = true;
          s.inbound.appMissing = appMissing;
        }),
      ),
    );
    const shown = () => currentError(useEngine.getState());
    const stop = useEngine.getState().connect();
    await flush();
    // Told by the snapshot alone: a window opened late shows it too.
    expect(shown()).toBe("app_not_found");
    emit({ type: "error", data: { direction: "inbound", code: "network" } });
    emit({ type: "error", data: { direction: "inbound", code: "app_not_found" } });
    expect(shown()).toBe("network");
    emit({
      type: "stateChanged",
      data: { direction: "inbound", state: { name: "streaming", blockCause: null } },
    });
    await flush();
    expect(shown()).toBe("app_not_found");
    useEngine.getState().setError(null);
    emit({ type: "devicesChanged" });
    await flush();
    expect(shown()).toBeNull();
    // Back, then closed again.
    for (appMissing of [false, true]) {
      emit({ type: "devicesChanged" });
      await flush();
    }
    expect(shown()).toBe("app_not_found");
    stop();
  });

  it("keeps the untranslated warning closed until speech is translated again", async () => {
    let emit: (event: EngineEvent) => void = () => {};
    listenMock.mockImplementation((_channel, handler) => {
      emit = (event) => (handler as (e: { payload: EngineEvent }) => void)({ payload: event });
      return Promise.resolve(() => {});
    });
    let untranslated = true;
    invokeMock.mockImplementation(() =>
      Promise.resolve(snapshot((s) => void (s.inbound.untranslated = untranslated))),
    );
    const stop = useEngine.getState().connect();
    await flush();
    useEngine.getState().dismissUntranslated();
    emit({ type: "devicesChanged" });
    await flush();
    expect(useEngine.getState().untranslatedDismissed).toBe(true);
    untranslated = false;
    emit({ type: "untranslatedChanged", data: { direction: "inbound", untranslated } });
    await flush();
    expect(useEngine.getState().snapshot?.inbound.untranslated).toBe(false);
    expect(useEngine.getState().untranslatedDismissed).toBe(false);
    stop();
  });

  it("does not read the snapshot once stopped before listening", async () => {
    let resolveListen: (stop: () => void) => void = () => {};
    listenMock.mockImplementation(() => new Promise((r) => (resolveListen = r)));
    invokeMock.mockImplementation(() => Promise.resolve(snapshot()));
    const stop = useEngine.getState().connect();
    stop();
    const unlisten = vi.fn();
    resolveListen(unlisten);
    await flush();
    expect(unlisten).toHaveBeenCalled();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
