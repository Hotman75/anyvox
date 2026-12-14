import { useCallback, useEffect, useRef, useState } from "react";
import { leaveTryVoice } from "../../ipc/engine";
import {
  onSettingsSection,
  requestedSettingsSection,
  type SettingsSection,
} from "../../ipc/window";
import { visibleSection } from "./sections";

/**
 * Section shown by the settings window, from `initial` then from the
 * requests the main window sends. Leaving "try my voice" ends the one this
 * window started (even if the switch to it was asked and not confirmed
 * yet), as closing the window does; Rust knows which window started it, so
 * merely visiting the section never changes the mode nor stops a
 * translation going on.
 */
export function useSettingsSection(initial: string | null) {
  const [section, setSection] = useState<SettingsSection>(() => visibleSection(initial));
  const current = useRef(section);

  const go = useCallback((next: SettingsSection) => {
    if (current.current === "tryVoice" && next !== "tryVoice") {
      void Promise.resolve(leaveTryVoice()).catch(() => {});
    }
    current.current = next;
    setSection(next);
  }, []);

  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    const show = (s: string) => {
      if (!stopped) go(visibleSection(s));
    };
    onSettingsSection(show).then(
      (stop) => {
        if (stopped) {
          stop();
          return;
        }
        unlisten = stop;
        requestedSettingsSection().then(show, () => {});
      },
      () => {
        // No event channel: the window stays on its first section.
      },
    );
    return () => {
      stopped = true;
      unlisten?.();
    };
  }, [go]);

  return [section, go] as const;
}
