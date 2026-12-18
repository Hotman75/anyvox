import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { setVoicePerPerson } from "../../ipc/settings";
import type { People } from "../../ipc/types";
import { useEngine } from "../../state/engine";

interface BubblePeopleProps {
  state: People;
  on: boolean;
}

/**
 * "One voice per person" in the bubble, translating or not. Its hover says
 * when it gave up, and why. Files to download: the main window's matter.
 */
export function BubblePeople({ state, on }: BubblePeopleProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  if (!state.available && !on) return null;
  const title = t("voicePerPerson.title");
  const gaveUp = state.fallback !== null;
  return (
    <div className="mini">
      <button
        type="button"
        className={gaveUp ? "repli" : undefined}
        aria-pressed={on}
        aria-label={title}
        title={gaveUp ? `${title} · ${t(`voicePerPerson.fallback.${state.fallback}`)}` : title}
        onClick={() => void setVoicePerPerson(!on).catch((e: unknown) => setError(errorCode(e)))}
      >
        <Icon name="people" />
      </button>
    </div>
  );
}
