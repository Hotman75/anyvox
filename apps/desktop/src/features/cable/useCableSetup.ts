import { useEffect, useState } from "react";
import { cableSetupStatus, installCable, openCablePage } from "../../ipc/cable";
import { errorCode } from "../../ipc/errors";
import type { CableSetupStatus, ErrorCode } from "../../ipc/types";

export type CableSetupState = ReturnType<typeof useCableSetup>;

/**
 * The virtual cable's set-up: where it stands, read again each time the
 * window comes back (the user may have installed it by hand), and the two
 * ways to install it.
 */
export function useCableSetup() {
  const [status, setStatus] = useState<CableSetupStatus | null>(null);
  const [installing, setInstalling] = useState(false);
  const [justInstalled, setJustInstalled] = useState(false);
  const [error, setError] = useState<ErrorCode | null>(null);

  useEffect(() => {
    let current = true;
    const read = async () => {
      try {
        const found = await cableSetupStatus();
        if (current) setStatus(found ?? null);
      } catch {
        // Nothing to offer: the written steps remain.
      }
    };
    void read();
    window.addEventListener("focus", read);
    return () => {
      current = false;
      window.removeEventListener("focus", read);
    };
  }, []);

  const install = async () => {
    if (installing) return;
    setInstalling(true);
    setError(null);
    try {
      const presence = await installCable();
      setJustInstalled(true);
      setStatus((before) => before && { ...before, presence });
    } catch (e) {
      setError(errorCode(e));
    } finally {
      setInstalling(false);
    }
  };

  const openPage = async () => {
    try {
      await openCablePage();
    } catch (e) {
      setError(errorCode(e));
    }
  };

  return { status, installing, justInstalled, error, install, openPage };
}
