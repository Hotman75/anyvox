import { create } from "zustand";
import { getSnapshot } from "../ipc/engine";
import { onEngineEvent } from "../ipc/events";
import type { EngineEvent, ErrorCode, Snapshot, VoiceOption } from "../ipc/types";
import { liftedByDeviceChoice } from "../lib/deviceErrors";

export interface EngineStore {
  snapshot: Snapshot | null;
  eventsReceived: number;
  lastError: ErrorCode | null;
  /** The user closed the message about the missing application. */
  appMissingDismissed: boolean;
  /** The user closed the warning about speech left untranslated. */
  untranslatedDismissed: boolean;
  /** Closes that warning, until speech is translated again. */
  dismissUntranslated: () => void;
  /** Options whose "gave up" message the user closed, until it gives up anew. */
  fallbackDismissed: Record<VoiceOption, boolean>;
  dismissFallback: (option: VoiceOption) => void;
  /** Records an error; `null` closes the one shown. */
  setError: (code: ErrorCode | null) => void;
  /** Listens to the engine, then reads its snapshot. Returns the cleanup. */
  connect: () => () => void;
}

const NONE_DISMISSED = { separateVoices: false, voicePerPerson: false };

/** Errors that a new key can lift. */
const KEY_ERRORS: ErrorCode[] = [
  "api_key_missing",
  "api_key_rejected",
  "key_verification_required",
  "billing_stopped",
  "quota_exceeded",
];

/** Errors told by the snapshot for as long as they last. */
const SNAPSHOT_ERRORS: ErrorCode[] = ["app_not_found", "usage_invalid"];

const isKeyError = (code: ErrorCode | null): boolean => code !== null && KEY_ERRORS.includes(code);

export const useEngine = create<EngineStore>((set, get) => {
  // Snapshot reads are numbered: an answer is applied only if it is newer
  // than the last one applied, so a slow read can never overwrite a newer
  // state. Events that arrive together are coalesced into one read.
  let lastRequest = 0;
  let lastApplied = 0;
  let scheduled = false;
  // The timer never goes back while translation stays on; it may restart
  // from zero only after translation was switched (an event says so).
  let switched = false;

  const elapsedAfter = (previous: Snapshot | null, next: Snapshot): number => {
    if (switched || !previous || !previous.translationEnabled || !next.translationEnabled) {
      return next.translationElapsedMs;
    }
    return Math.max(previous.translationElapsedMs, next.translationElapsedMs);
  };

  const read = () => {
    const request = ++lastRequest;
    void getSnapshot().then(
      (snapshot) => {
        if (request <= lastApplied) return;
        lastApplied = request;
        const translationElapsedMs = elapsedAfter(get().snapshot, snapshot);
        switched = false;
        set((s) => ({
          snapshot: { ...snapshot, translationElapsedMs },
          // Found again: should it close later, that is worth telling anew.
          appMissingDismissed: s.appMissingDismissed && snapshot.inbound.appMissing,
          untranslatedDismissed:
            s.untranslatedDismissed &&
            (snapshot.inbound.untranslated || snapshot.outbound.untranslated),
          fallbackDismissed: {
            separateVoices:
              s.fallbackDismissed.separateVoices && snapshot.separation.fallback !== null,
            voicePerPerson: s.fallbackDismissed.voicePerPerson && snapshot.people.fallback !== null,
          },
        }));
      },
      () => {
        // The engine is stopping: keep the last known state.
      },
    );
  };

  const refresh = () => {
    if (scheduled) return;
    scheduled = true;
    queueMicrotask(() => {
      scheduled = false;
      read();
    });
  };

  const apply = (event: EngineEvent) => {
    set((s) => ({ eventsReceived: s.eventsReceived + 1 }));
    switch (event.type) {
      case "error":
        // A missing application is read in the snapshot, which tells for how
        // long it lasts; here it would only hide another error. Same for a
        // usage reset.
        if (!SNAPSHOT_ERRORS.includes(event.data.code)) set({ lastError: event.data.code });
        break;
      case "translationEnabledChanged":
        switched = true;
        set({ appMissingDismissed: false, untranslatedDismissed: false });
        // Started again: the automatic stop is over, an option that gave up tries anew.
        if (event.data) set({ fallbackDismissed: NONE_DISMISSED });
        if (event.data && get().lastError === "idle_stopped") set({ lastError: null });
        break;
      case "apiKeyPresenceChanged":
        // A new key: a key error from before is no longer current.
        if (event.data && isKeyError(get().lastError)) set({ lastError: null });
        break;
      case "settingsChanged": {
        // Other devices chosen while stopped: the next start tells whether
        // they work. While they are in use (translation or voice trial), the
        // engine does not tell the same error twice: it stays.
        const { snapshot, lastError } = get();
        if (
          !snapshot?.translationEnabled &&
          snapshot?.mode !== "tryVoice" &&
          liftedByDeviceChoice(lastError, snapshot?.settings, event.data)
        ) {
          set({ lastError: null });
        }
        break;
      }
      case "keyInUseChanged":
        // Another key: a key error from the previous one no longer applies.
        if (isKeyError(get().lastError)) set({ lastError: null });
        break;
      case "stateChanged":
        // Translating again: the engine has recovered. Listening has no
        // outbound session, so its inbound one tells.
        if (
          event.data.state.name === "streaming" &&
          (event.data.direction === "outbound" || get().snapshot?.mode === "listen")
        ) {
          set({ lastError: null });
        }
        break;
      case "modeChanged":
        // An error of the previous mode no longer applies.
        set({ lastError: null, appMissingDismissed: false, untranslatedDismissed: false });
        break;
      case "translationElapsed": {
        // Once a second while on: updated in place, no snapshot read.
        const elapsed = event.data;
        set((s) => {
          if (!s.snapshot) return {};
          if (!switched && elapsed < s.snapshot.translationElapsedMs) return {};
          return { snapshot: { ...s.snapshot, translationElapsedMs: elapsed } };
        });
        return;
      }
      case "recordingChanged": {
        // Once a second at most while it grows: updated in place.
        const recording = event.data;
        set((s) => (s.snapshot ? { snapshot: { ...s.snapshot, recording } } : {}));
        return;
      }
      default:
        break;
    }
    // The engine publishes its snapshot before its events: re-reading it is
    // always consistent.
    refresh();
  };

  return {
    snapshot: null,
    eventsReceived: 0,
    lastError: null,
    appMissingDismissed: false,
    untranslatedDismissed: false,
    dismissUntranslated: () => set({ untranslatedDismissed: true }),
    fallbackDismissed: NONE_DISMISSED,
    dismissFallback: (option) =>
      set((s) => ({ fallbackDismissed: { ...s.fallbackDismissed, [option]: true } })),
    setError: (code) =>
      set((s) =>
        code === null && s.lastError === null
          ? { appMissingDismissed: true }
          : { lastError: code },
      ),
    connect: () => {
      let stopped = false;
      let unlisten: (() => void) | null = null;
      // Listen first, so nothing published after the snapshot is missed.
      onEngineEvent(apply).then(
        (stop) => {
          if (stopped) {
            stop();
            return;
          }
          unlisten = stop;
          read();
        },
        () => {
          // No event channel: still show the state once.
          if (!stopped) read();
        },
      );
      return () => {
        stopped = true;
        unlisten?.();
      };
    },
  };
});
