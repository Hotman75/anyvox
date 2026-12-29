import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import { bandActive, toggleSubtitles } from "../text-panel/receive";

/** Shows or hides the subtitle band, the text of the translation in its own window. */
export function SubtitlesButton() {
  const { t } = useTranslation();
  const settings = useEngine((s) => s.snapshot?.settings);
  const setError = useEngine((s) => s.setError);
  if (!settings) return null;
  const shown = bandActive(settings);
  const label = t(shown ? "bubble.hideText" : "bubble.showText");
  return (
    <button
      type="button"
      className={shown ? "outil ouvert" : "outil"}
      aria-label={label}
      title={label}
      onClick={() => void toggleSubtitles(settings).catch((e: unknown) => setError(errorCode(e)))}
    >
      <Icon name="text" />
    </button>
  );
}
