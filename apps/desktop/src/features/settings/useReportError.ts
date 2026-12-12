import { useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode } from "../../ipc/types";

/** Error code of the last failed command of a section, shown in place. */
export function useReportError() {
  const [error, setError] = useState<ErrorCode | null>(null);
  const run = (action: Promise<unknown>) => {
    setError(null);
    action.catch((e: unknown) => setError(errorCode(e)));
  };
  return { error, clear: () => setError(null), run };
}
