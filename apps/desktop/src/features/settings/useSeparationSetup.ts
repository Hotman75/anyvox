import { useEffect, useState } from "react";
import { onSeparationSetup, separationSetupStatus } from "../../ipc/separation";
import type { SeparationSetup } from "../../ipc/types";

const UNKNOWN: SeparationSetup = { downloadBytes: null, progress: null, error: null };

/**
 * Where the download of the files that tell people apart stands; `null`
 * until the shell answers.
 */
export function useSeparationSetup(): SeparationSetup | null {
  const [setup, setSetup] = useState<SeparationSetup | null>(null);
  useEffect(() => {
    let closed = false;
    let told = false;
    // Unknown: nothing is offered.
    const adopt = (value: SeparationSetup | undefined) => {
      if (!closed) setSetup(value ?? UNKNOWN);
    };
    const listening = onSeparationSetup((value) => {
      told = true;
      adopt(value);
    });
    listening
      // No shell (tests, plain browser): no changes.
      .catch(() => {})
      .then(separationSetupStatus)
      .catch(() => undefined)
      // A change told meanwhile is newer than this answer.
      .then((answer) => !told && adopt(answer));
    return () => {
      closed = true;
      void listening.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return setup;
}
