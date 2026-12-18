import { useCallback, useEffect, useRef, useState } from "react";
import { onboardingEntry, postponeOnboarding } from "../../ipc/onboarding";
import type { OnboardingEntry } from "../../ipc/onboarding";

/**
 * How to enter the walkthrough while it is `unfinished`; null until Rust
 * answers. Rust keeps it: this window is destroyed behind the bubble. Read
 * again when the settings close: they may have asked for the walkthrough
 * after "Later", which changes nothing in the snapshot. Also when the
 * window is brought forward.
 */
export function useOnboardingEntry(unfinished: boolean, settingsOpen: boolean) {
  const [entry, setEntry] = useState<OnboardingEntry | null>(null);
  // Only the answer to the latest request counts, none once "Later" is pressed.
  const request = useRef(0);
  const read = useCallback(() => {
    const asked = ++request.current;
    const take = (answer: OnboardingEntry) => {
      if (asked === request.current) setEntry(answer);
    };
    onboardingEntry().then(take, () => take("unfinished"));
  }, []);

  useEffect(() => {
    if (!unfinished) return;
    read();
    window.addEventListener("focus", read);
    return () => {
      window.removeEventListener("focus", read);
      request.current++;
      setEntry(null);
    };
  }, [unfinished, read]);

  const wasOpen = useRef(settingsOpen);
  useEffect(() => {
    const closed = wasOpen.current && !settingsOpen;
    wasOpen.current = settingsOpen;
    if (closed && unfinished) read();
  }, [settingsOpen, unfinished, read]);

  const postpone = useCallback(() => {
    request.current++;
    setEntry("postponed");
    // Refused: "Later" then only holds until the window is brought forward.
    postponeOnboarding().catch(() => {});
  }, []);
  return { entry, postpone };
}
