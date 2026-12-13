import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Slider } from "../../components/ui/Slider";

/** Lowest "volume of the original" the engine accepts, in percent. */
export const ORIGINAL_VOLUME_FLOOR = 5;

interface OriginalVolumeProps {
  /** Saved volume, in percent of the application's own level. */
  percent: number;
  onChange: (percent: number) => void;
}

/**
 * How low the application goes while its translation plays: lowered, not
 * cut, so effects and music stay audible. Back to its own level between
 * sentences.
 */
export function OriginalVolume({ percent, onChange }: OriginalVolumeProps) {
  const { t } = useTranslation();
  return (
    <div className="vol">
      <div className="vol-t">
        <Icon name="speaker" />
        <span id="listen-vol">{t("listen.originalVolume")}</span>
      </div>
      <Slider
        labelledBy="listen-vol"
        value={percent}
        min={ORIGINAL_VOLUME_FLOOR}
        valueText={(value) => t("audio.percent", { value })}
        onCommit={onChange}
      />
      <small>{t("listen.originalVolumeHint")}</small>
    </div>
  );
}
