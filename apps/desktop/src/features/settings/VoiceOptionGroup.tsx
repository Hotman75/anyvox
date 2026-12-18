import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Switch } from "../../components/ui/Switch";
import { Row } from "./Row";
import type { VoiceOptionView } from "./voiceOption";
import { VoiceOptionDownload } from "./VoiceOptionDownload";

interface VoiceOptionGroupProps {
  view: VoiceOptionView;
  /** The files of the other option are being downloaded. */
  waiting: boolean;
  onChange: (on: boolean) => void;
}

/** One option: what it does, its files, and its cost before it is turned on. */
export function VoiceOptionGroup({ view, waiting, onChange }: VoiceOptionGroupProps) {
  const { t } = useTranslation();
  const { option, state, on, setup, bytes, offered } = view;
  const id = `a-${option}`;
  return (
    <div className="option-voix">
      <div className="group">
        <Row
          id={id}
          title={t(`voiceOptions.${option}.title`)}
          hint={t(`voiceOptions.${option}.hint`)}
        >
          {(state.available || on) && <Switch labelledBy={id} checked={on} onChange={onChange} />}
        </Row>
        {setup && bytes !== null && (
          <VoiceOptionDownload option={option} setup={setup} bytes={bytes} waiting={waiting} />
        )}
      </div>
      {!state.available && on && (
        <Note tone="warn" role="status">
          <p>{t("voiceOptions.missing")}</p>
        </Note>
      )}
      {offered && <p className="pied">{t(`voiceOptions.${option}.price`)}</p>}
    </div>
  );
}
