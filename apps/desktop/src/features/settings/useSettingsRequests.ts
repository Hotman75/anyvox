import { useEffect } from "react";
import { onSettingsAsked, takeSettingsSection } from "../../ipc/window";
import { useSettingsPage } from "../../state/settingsPage";
import { settingsPage } from "./sections";

/** Opens the settings when the tray asks for them, before or after loading. */
export function useSettingsRequests() {
  const open = useSettingsPage((s) => s.open);
  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    const take = () => {
      Promise.resolve(takeSettingsSection()).then(
        (asked) => {
          if (asked && !stopped) open(settingsPage(asked));
        },
        () => {},
      );
    };
    onSettingsAsked(take).then(
      (stop) => {
        if (stopped) {
          stop();
          return;
        }
        unlisten = stop;
        take();
      },
      () => {
        // No event channel: the settings still open from this window.
      },
    );
    return () => {
      stopped = true;
      unlisten?.();
    };
  }, [open]);
}
