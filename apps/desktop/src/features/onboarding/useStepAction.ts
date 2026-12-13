import { useCallback, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode } from "../../ipc/types";

/** Runs a command of the walkthrough; `then` only once it worked. */
export type Attempt = (action: Promise<unknown> | undefined, then?: () => void) => void;

/**
 * Commands of the walkthrough and the error of the last one that failed,
 * shown above the step's buttons.
 */
export function useStepAction() {
  const [error, setError] = useState<ErrorCode | null>(null);
  const attempt: Attempt = useCallback((action, then) => {
    setError(null);
    // A command may give back nothing (mocks): it counts as done.
    Promise.resolve(action).then(
      () => then?.(),
      (e: unknown) => setError(errorCode(e)),
    );
  }, []);
  const clear = useCallback(() => setError(null), []);
  return { error, clear, attempt };
}
