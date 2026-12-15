import type { ErrorCode } from "../ipc/types";
import type { EngineStore } from "../state/engine";

/**
 * The error to show now: the last one, otherwise the application listened
 * to being missing. The engine looks for the remembered application even
 * while translation is off: not finding it is no problem then (Start asks
 * which application to translate), so it counts only while translating.
 */
export function currentError({
  snapshot,
  lastError,
  appMissingDismissed,
}: Pick<EngineStore, "snapshot" | "lastError" | "appMissingDismissed">): ErrorCode | null {
  if (lastError !== null) return lastError;
  const missing = snapshot?.translationEnabled && snapshot.inbound.appMissing;
  return missing && !appMissingDismissed ? "app_not_found" : null;
}
