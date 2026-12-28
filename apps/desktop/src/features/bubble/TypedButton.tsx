import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { onTypedWindowOpen, toggleTypedWindow, typedWindowOpen } from "../../ipc/window";
import { useEngine } from "../../state/engine";

/** Opens the typed translation under the bubble, or closes it. */
export function TypedButton() {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const open = useTypedOpen();
  const label = t("bubble.typed");
  return (
    <button
      type="button"
      className={open ? "clavier ouvert" : "clavier"}
      aria-label={label}
      aria-pressed={open}
      title={label}
      onClick={() => void toggleTypedWindow().catch((e: unknown) => setError(errorCode(e)))}
    >
      <Icon name="keyboard" />
    </button>
  );
}

/** Whether the window is open: read once listening, then followed. */
function useTypedOpen(): boolean {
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
      // Only the look of the button depends on it.
      .catch(() => {});
    return () => {
      left = true;
      void listening.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return open;
}
