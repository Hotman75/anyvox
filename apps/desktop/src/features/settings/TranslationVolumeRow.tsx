import { useTranslation } from "react-i18next";
import { Slider } from "../../components/ui/Slider";
import { Row } from "./Row";

interface TranslationVolumeRowProps {
  /** Saved volume, in percent. */
  percent: number;
  onChange: (percent: number) => void;
}

/** Volume of the other person's translated voice, in the headphones. */
export function TranslationVolumeRow({ percent, onChange }: TranslationVolumeRowProps) {
  const { t } = useTranslation();
  return (
    <Row id="a-vol" title={t("audio.translationVolume")} hint={t("audio.translationVolumeHint")}>
      <Slider
        labelledBy="a-vol"
        value={percent}
        valueText={(value) => t("audio.percent", { value })}
        onCommit={onChange}
      />
    </Row>
  );
}
