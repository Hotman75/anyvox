import type { Snapshot, UpdateStage, UpdateStatus } from "../ipc/types";

const STAGES: readonly UpdateStage[] = ["none", "available", "downloading", "installing"];

/** `value` if it is a status the interface can read, else `null`. */
export function asUpdateStatus(value: unknown): UpdateStatus | null {
  if (typeof value !== "object" || value === null) return null;
  const status = value as UpdateStatus;
  return typeof status.supported === "boolean" && STAGES.includes(status.stage) ? status : null;
}

/** The update was accepted: being downloaded or installed. */
export const isUpdating = (status: UpdateStatus): boolean =>
  status.stage === "downloading" || status.stage === "installing";

/** What must end before Anyvox can close to update itself. */
export type UpdateBlock = "translation" | "recording";

/**
 * Why the shell would refuse to install now (same rule as `updates/guard.rs`,
 * which has the last word); `null` when it would not.
 */
export function updateBlock(snapshot: Snapshot): UpdateBlock | null {
  if (snapshot.translationEnabled || snapshot.mode === "tryVoice") return "translation";
  const { saving, state } = snapshot.recording;
  return saving || state !== "empty" ? "recording" : null;
}
