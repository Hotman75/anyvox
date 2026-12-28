import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import type { ReceivedAs, Settings } from "../../ipc/types";
import { Row } from "../settings/Row";
import { chooseReceivedAs } from "./receive";

interface ReceivedAsRowProps {
  settings: Settings;
  run: (change: Promise<void>) => void;
}

/** Settings row: the others' voice, their text, or both. */
export function ReceivedAsRow({ settings, run }: ReceivedAsRowProps) {
  const { t } = useTranslation();
  return (
    <Row id="a-received" title={t("text.received")} hint={t(`text.receivedHint.${settings.receivedAs}`)}>
      <Segmented<ReceivedAs>
        role="radiogroup"
        labelledBy="a-received"
        value={settings.receivedAs}
        onChange={(v) => run(chooseReceivedAs(v, settings))}
        options={[
          { value: "voice", label: t("text.voice") },
          { value: "voiceAndText", label: t("text.voiceAndText") },
          { value: "text", label: t("text.textOnly") },
        ]}
      />
    </Row>
  );
}
