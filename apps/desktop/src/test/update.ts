import type { UpdateStatus } from "../ipc/types";

/** An update offered to an installed copy. */
export const updateStatus = (change: Partial<UpdateStatus> = {}): UpdateStatus => ({
  supported: true,
  stage: "available",
  version: "0.2.0",
  progress: null,
  postponed: false,
  error: null,
  ...change,
});
