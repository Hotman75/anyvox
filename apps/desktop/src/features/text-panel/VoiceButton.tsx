import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { othersTranslated, toggleVoice } from "./receive";
import "./panel-button.css";

/**
 * Silences the others' translated voice, or brings it back, while their text
 * goes on. Off when nobody else is translated: there is no voice to silence.
 */
export function VoiceButton({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const { settings } = snapshot;
  const available = othersTranslated(snapshot);
  const silent = settings.receivedAs === "text";
  const action = t(silent ? "text.voiceOn" : "text.voiceOff");
  const label = available ? action : t("text.noVoice");
  return (
    <button
      type="button"
      className="bouton-volet"
      aria-label={label}
      title={label}
      disabled={!available}
      onClick={() => toggleVoice(settings).catch((e: unknown) => setError(errorCode(e)))}
    >
      <Icon name={silent ? "speakerOff" : "speaker"} />
    </button>
  );
}
