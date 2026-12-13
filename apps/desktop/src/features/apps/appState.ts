import type { App } from "../../ipc/types";

/** What an application line tells about the chosen application. */
export type AppLineState =
  /** None chosen. */
  | "none"
  /** Chosen and playing sound. */
  | "playing"
  /** Chosen but silent for now (the engine lists applications playing sound). */
  | "muted"
  /** Chosen but gone: the engine could not find it. */
  | "absent";

/**
 * State of the saved choice `value` among the applications playing sound
 * (`apps`). `gone` is set by the caller when the engine said the application
 * does not exist any more (`app_not_found`).
 */
export function appLineState(value: string | null, apps: App[], gone = false): AppLineState {
  if (value === null) return "none";
  if (apps.some((a) => a.id === value)) return "playing";
  return gone ? "absent" : "muted";
}
