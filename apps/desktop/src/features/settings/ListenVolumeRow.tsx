import { useTranslation } from "react-i18next";
import { Slider } from "../../components/ui/Slider";
import { Row } from "./Row";

/** Lowest "volume of the original" the engine accepts, in percent. */
export const ORIGINAL_VOLUME_FLOOR = 5;

interface ListenVolumeRowProps {
  /** Saved volume, in percent of the application's own level. */
  percent: number;
  onChange: (percent: number) => void;
}

/** "Listen" mode: how low the application goes while its translation plays. */
export function ListenVolumeRow({ percent, onChange }: ListenVolumeRowProps) {
  const { t } = useTranslation();
  return (
    <Row id="a-listen-vol" title={t("listen.originalVolume")} hint={t("listen.originalVolumeHint")}>
      <Slider
        labelledBy="a-listen-vol"
        value={percent}
        min={ORIGINAL_VOLUME_FLOOR}
        valueText={(value) => t("audio.percent", { value })}
        onCommit={onChange}
      />
    </Row>
  );
}
