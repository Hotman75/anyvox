import { useEffect, useState } from "react";
import { onSeparationSetup, separationSetupStatus } from "../../ipc/separation";
import type { SeparationSetup } from "../../ipc/types";

/** Where the download of the files stands; `null` until the shell answers. */
export function useSeparationSetup(): SeparationSetup | null {
  const [setup, setSetup] = useState<SeparationSetup | null>(null);
  useEffect(() => {
    let closed = false;
    let told = false;
    const adopt = (value: SeparationSetup | undefined) => {
      if (!closed && value) setSetup(value);
    };
    const listening = onSeparationSetup((value) => {
      told = true;
      adopt(value);
    });
    listening
      // No shell (tests, plain browser): no changes.
      .catch(() => {})
      .then(separationSetupStatus)
      // A change told meanwhile is newer than this answer.
      .then((answer) => !told && adopt(answer))
      // Unknown: nothing is offered.
      .catch(() => {});
    return () => {
      closed = true;
      void listening.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return setup;
}
