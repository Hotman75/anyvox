import type { Snapshot } from "../../ipc/types";

/**
 * Same rule as the engine: the key in use cannot change while a translation
 * actually runs (on and not blocked) or while "Try my voice" runs. Off, warm
 * or blocked (key rejected, quota...), it can.
 */
export function keySwitchBusy(snapshot: Snapshot): boolean {
  const running = snapshot.translationEnabled || snapshot.mode === "tryVoice";
  return running && snapshot.outbound.state.name !== "blocked";
}
