import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Switch } from "../../components/ui/Switch";
import { setVoicePerPerson } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { useVoicePerPerson } from "../settings/useVoicePerPerson";
import "./people-switch.css";

interface PeopleSwitchProps {
  snapshot: Snapshot;
  /** Opens Settings > Audio, where its files are downloaded. */
  onSetUp: () => void;
  onError: (e: unknown) => void;
}

const TITLE_ID = "people-switch";

/**
 * "One voice per person" at hand, translating or not. Its files still to
 * download: the settings tell their size and the cost first.
 */
export function PeopleSwitch({ snapshot, onSetUp, onError }: PeopleSwitchProps) {
  const { t } = useTranslation();
  const { state, on, setup, bytes, offered } = useVoicePerPerson(snapshot);
  if (!offered && !on) return null;
  const progress = setup?.progress ?? null;
  return (
    <div className="par-personne">
      <Icon name="people" />
      <span id={TITLE_ID}>{t("voicePerPerson.title")}</span>
      {state.state === "preparing" && <small role="status">{t("voicePerPerson.preparing")}</small>}
      {bytes !== null && (
        <button type="button" className="lien" aria-describedby={TITLE_ID} onClick={onSetUp}>
          {progress === null
            ? t("voicePerPerson.setUp")
            : t("voicePerPerson.percent", { percent: progress })}
        </button>
      )}
      {(state.available || on) && (
        <Switch
          labelledBy={TITLE_ID}
          checked={on}
          onChange={(next) => void setVoicePerPerson(next).catch(onError)}
        />
      )}
    </div>
  );
}
