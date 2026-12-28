import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { toggleTypedWindow } from "../../ipc/window";
import { useEngine } from "../../state/engine";
import { useTypedOpen } from "../typed-text/useTypedOpen";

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
