import { useEffect, useState } from "react";
import { onTypedWindowOpen, typedWindowOpen } from "../../ipc/window";

/** Whether the floating typed translation is open: read once listening, then followed. */
export function useTypedOpen(): boolean {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let left = false;
    let told = false;
    const listening = onTypedWindowOpen((now) => {
      told = true;
      if (!left) setOpen(now);
    });
    listening
      .then(typedWindowOpen)
      // What an event said meanwhile is newer.
      .then((now) => !left && !told && setOpen(now === true))
      // Only the look of a button depends on it.
      .catch(() => {});
    return () => {
      left = true;
      void listening.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return open;
}
