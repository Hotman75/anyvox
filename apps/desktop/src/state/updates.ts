import { useEffect } from "react";
import { create } from "zustand";
import type { UpdateStatus } from "../ipc/types";
import { getUpdateStatus, onUpdateStatus } from "../ipc/updates";
import { asUpdateStatus } from "../lib/updateStatus";

interface UpdateStore {
  /** `null` until the shell answers. */
  status: UpdateStatus | null;
}

export const useUpdateStore = create<UpdateStore>(() => ({ status: null }));

let loading: Promise<void> | null = null;

/**
 * Follows the update's status, once per window, then asks for the current
 * one. Failures leave it unknown: nothing is offered.
 */
export function loadUpdateStatus(): Promise<void> {
  loading ??= (async () => {
    let told = false;
    const adopt = (value: unknown) => {
      const status = asUpdateStatus(value);
      if (status) useUpdateStore.setState({ status });
      return status !== null;
    };
    try {
      await onUpdateStatus((value) => {
        told = adopt(value) || told;
      });
    } catch {
      // No shell (tests, plain browser): no changes.
    }
    try {
      const answer = await getUpdateStatus();
      // A change told meanwhile is newer than this answer.
      if (!told) adopt(answer);
    } catch {
      // Unknown: nothing is offered.
    }
  })();
  return loading;
}

/** The update's status, re-rendering at every change; `null` when unknown. */
export function useUpdateStatus(): UpdateStatus | null {
  useEffect(() => {
    void loadUpdateStatus();
  }, []);
  return useUpdateStore((s) => s.status);
}

/** Unknown again, and asked again on next use. For tests. */
export function resetUpdateStatus(): void {
  loading = null;
  useUpdateStore.setState({ status: null });
}
