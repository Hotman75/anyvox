import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import { toggleTextPanel } from "./receive";

/** Shows or hides the text panel, from the title bar. */
export function TextPanelButton() {
  const { t } = useTranslation();
  const settings = useEngine((s) => s.snapshot?.settings);
  const setError = useEngine((s) => s.setError);
  if (!settings) return null;
  const label = t(settings.textPanelOpen ? "text.hide" : "text.show");
  return (
    <button
      type="button"
      className="volet"
      aria-label={label}
      aria-expanded={settings.textPanelOpen}
      title={label}
      onClick={() => toggleTextPanel(settings).catch((e) => setError(errorCode(e)))}
    >
      <Icon name="panel" />
    </button>
  );
}
