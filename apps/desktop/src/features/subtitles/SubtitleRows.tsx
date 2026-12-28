import { useTranslation } from "react-i18next";
import { Switch } from "../../components/ui/Switch";
import { setSubtitlesOwnWords, setSubtitlesPinned } from "../../ipc/text";
import type { Settings } from "../../ipc/types";
import { Row } from "../settings/Row";
import { bandActive, toggleSubtitles } from "../text-panel/receive";

interface SubtitleRowsProps {
  settings: Settings;
  run: (change: Promise<void>) => void;
}

/** Settings rows: the subtitle band and, while it shows, its options. */
export function SubtitleRows({ settings, run }: SubtitleRowsProps) {
  const { t } = useTranslation();
  const active = bandActive(settings);
  return (
    <>
      <Row id="a-band" title={t("subtitles.band")} hint={t("subtitles.bandHint")}>
        <Switch
          labelledBy="a-band"
          checked={active}
          onChange={() => run(toggleSubtitles(settings))}
        />
      </Row>
      {active && (
        <>
          <Row id="a-band-pin" title={t("subtitles.pin")} hint={t("subtitles.pinRowHint")}>
            <Switch
              labelledBy="a-band-pin"
              checked={settings.subtitlesPinned}
              onChange={(on) => run(setSubtitlesPinned(on))}
            />
          </Row>
          <Row id="a-band-own" title={t("subtitles.ownWords")} hint={t("subtitles.ownWordsHint")}>
            <Switch
              labelledBy="a-band-own"
              checked={settings.subtitlesOwnWords}
              onChange={(on) => run(setSubtitlesOwnWords(on))}
            />
          </Row>
        </>
      )}
    </>
  );
}
