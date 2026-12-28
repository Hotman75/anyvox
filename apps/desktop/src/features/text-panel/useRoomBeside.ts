import { useEffect, useState } from "react";
import { widenMain } from "../../ipc/window";

/** Width of the panel, in CSS pixels: that of the modes beside it. */
const PANEL_WIDTH = 360;

/**
 * Widens the main window while `wanted`. Returns whether the room is there:
 * the panel waits for it, so that the modes are never squeezed.
 */
export function useRoomBeside(wanted: boolean): boolean {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    let current = true;
    const done = () => {
      if (current) setReady(wanted);
    };
    if (!wanted) setReady(false);
    Promise.resolve(widenMain(wanted ? PANEL_WIDTH : 0)).then(done, done);
    return () => {
      current = false;
    };
  }, [wanted]);
  return wanted && ready;
}
