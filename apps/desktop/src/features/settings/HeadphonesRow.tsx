import { useTranslation } from "react-i18next";
import { Select } from "../../components/ui/Select";
import type { Device } from "../../ipc/types";
import { Row } from "./Row";

const DEFAULT = "default";

interface HeadphonesRowProps {
  /** Playback endpoints. */
  render: Device[];
  /** Saved choice; `null` follows Windows. */
  value: string | null;
  onChange: (id: string | null) => void;
}

/**
 * Where the user hears the other person, translated (and the voice try).
 * The virtual cable is where Anyvox speaks to the call: never offered here.
 */
export function HeadphonesRow({ render, value, onChange }: HeadphonesRowProps) {
  const { t } = useTranslation();
  const options = [
    { value: DEFAULT, label: t("audio.systemDefault") },
    ...render.filter((d) => d.kind === "physical").map((d) => ({ value: d.id, label: d.name })),
  ];
  return (
    <Row id="a-head" title={t("audio.headphones")} hint={t("audio.headphonesHint")}>
      <Select
        labelledBy="a-head"
        icon="head"
        className="ligne-sel"
        value={value ?? DEFAULT}
        options={options}
        fallbackLabel={t("audio.headphonesMissing")}
        onChange={(v) => onChange(v === DEFAULT ? null : v)}
      />
    </Row>
  );
}
