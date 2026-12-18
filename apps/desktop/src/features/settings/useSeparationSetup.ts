import { useEffect, useState } from "react";
import { onSeparationSetup, separationSetupStatus } from "../../ipc/separation";
import type { SeparationSetup, VoiceOption } from "../../ipc/types";

/**
 * Where the download of the files of `option` stands; `null` until the shell
 * answers.
 */
export function useSeparationSetup(option: VoiceOption): SeparationSetup | null {
  const [setup, setSetup] = useState<SeparationSetup | null>(null);
  useEffect(() => {
    const unknown: SeparationSetup = { option, downloadBytes: null, progress: null, error: null };
    let closed = false;
    let told = false;
    // Unknown: nothing is offered.
    const adopt = (value: SeparationSetup | undefined) => {
      if (!closed) setSetup(value ?? unknown);
    };
    const listening = onSeparationSetup((value) => {
      // Both options share the channel.
      if (value.option !== option) return;
      told = true;
      adopt(value);
    });
    listening
      // No shell (tests, plain browser): no changes.
      .catch(() => {})
      .then(() => separationSetupStatus(option))
      .catch(() => undefined)
      // A change told meanwhile is newer than this answer.
      .then((answer) => !told && adopt(answer));
    return () => {
      closed = true;
      void listening.then((stop) => stop()).catch(() => {});
    };
  }, [option]);
  return setup;
}
