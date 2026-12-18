import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Switch } from "../../components/ui/Switch";
import { setVoicePerPerson } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { Row } from "./Row";
import { useVoicePerPerson } from "./useVoicePerPerson";
import { VoicePerPersonDownload } from "./VoicePerPersonDownload";

interface PeopleOptionsProps {
  snapshot: Snapshot;
  run: (action: Promise<unknown>) => void;
}

const TITLE_ID = "a-voice-per-person";

/**
 * Several people heard, a voice for each: what it does, its files, and its
 * cost before it is turned on. Shown where the computer has what it needs
 * or can download it, or while it is on, so it can be turned off.
 */
export function PeopleOptions({ snapshot, run }: PeopleOptionsProps) {
  const { t } = useTranslation();
  const { state, on, setup, bytes, offered } = useVoicePerPerson(snapshot);
  if (!offered && !on) return null;
  return (
    <>
      <h2>{t("voicePerPerson.heading")}</h2>
      <div className="group">
        <Row id={TITLE_ID} title={t("voicePerPerson.title")} hint={t("voicePerPerson.hint")}>
          {(state.available || on) && (
            <Switch
              labelledBy={TITLE_ID}
              checked={on}
              onChange={(next) => run(setVoicePerPerson(next))}
            />
          )}
        </Row>
        {setup && bytes !== null && <VoicePerPersonDownload setup={setup} bytes={bytes} />}
      </div>
      {!state.available && on && (
        <Note tone="warn" role="status">
          <p>{t("voicePerPerson.missing")}</p>
        </Note>
      )}
      {offered && <p className="pied">{t("voicePerPerson.price")}</p>}
    </>
  );
}
