import { useTranslation } from "react-i18next";
import type { Snapshot } from "../../ipc/types";
import { setVoiceOption, useVoiceOptions } from "./useVoiceOptions";
import { VoiceOptionGroup } from "./VoiceOptionGroup";

interface PeopleOptionsProps {
  snapshot: Snapshot;
  run: (action: Promise<unknown>) => void;
}

/**
 * Several people heard: a voice for each, or two speaking at once told
 * apart. Each is shown where the computer has what it needs or can download
 * it, or while the choice is on, so it can be turned off.
 */
export function PeopleOptions({ snapshot, run }: PeopleOptionsProps) {
  const { t } = useTranslation();
  const { views, downloading } = useVoiceOptions(snapshot);
  const shown = views.filter((v) => v.offered || v.on);
  if (shown.length === 0) return null;
  return (
    <>
      <h2>{t("voiceOptions.heading")}</h2>
      {shown.length > 1 && <p className="intro">{t("voiceOptions.oneAtATime")}</p>}
      {shown.map((view) => (
        <VoiceOptionGroup
          key={view.option}
          view={view}
          waiting={downloading && view.setup?.progress == null}
          onChange={(on) => run(setVoiceOption(view.option, on))}
        />
      ))}
    </>
  );
}
