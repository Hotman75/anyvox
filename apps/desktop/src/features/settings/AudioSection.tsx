import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Select } from "../../components/ui/Select";
import { Switch } from "../../components/ui/Switch";
import { selectMicrophone } from "../../ipc/devices";
import { setDirectionEnabled } from "../../ipc/engine";
import type { Snapshot } from "../../ipc/types";
import { CableGuide } from "./CableGuide";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

const DEFAULT = "default";

/** Microphone, virtual cable state and the directions of the Call mode. */
export function AudioSection({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  const [guide, setGuide] = useState(false);
  const { devices, settings } = snapshot;
  const cable = devices.virtualMic;

  // The cable is where Anyvox speaks: it is never offered as the microphone.
  const microphones = devices.capture.filter((d) => d.kind === "physical");
  const micOptions = [
    { value: DEFAULT, label: t("audio.systemDefault") },
    ...microphones.map((d) => ({ value: d.id, label: d.name })),
  ];

  return (
    <section aria-labelledby="audio-title">
      <h1 id="audio-title">{t("settings.nav.audio")}</h1>
      <h2>{t("audio.devices")}</h2>
      <div className="group">
        <Row id="a-mic" title={t("audio.microphone")}>
          <Select
            labelledBy="a-mic"
            icon="mic"
            className="ligne-sel"
            value={settings.microphone ?? DEFAULT}
            options={micOptions}
            fallbackLabel={t("audio.microphoneMissing")}
            onChange={(v) => run(selectMicrophone(v === DEFAULT ? null : v))}
          />
        </Row>
        <Row
          title={t("audio.cable")}
          hint={
            <>
              {t("audio.cableHint")}{" "}
              <button type="button" className="lien" aria-expanded={guide} onClick={() => setGuide((g) => !g)}>
                {t("audio.howTo")}
              </button>
            </>
          }
        >
          <span className="etat" role="status">
            <i className={cable.status === "ready" ? "pt" : "pt err"} />
            {t(cable.status === "ready" ? "audio.cableReady" : "audio.cableMissing")}
          </span>
        </Row>
      </div>
      {cable.status === "ready" && cable.isDefaultMicrophone && (
        <Note tone="warn">
          <p>{t("audio.cableIsDefault")}</p>
        </Note>
      )}
      {guide && <CableGuide installed={cable.status === "ready"} />}

      <h2>{t("audio.callMode")}</h2>
      <div className="group">
        <Row id="a-out" title={t("audio.translateMine")} hint={t("audio.translateMineHint")}>
          <Switch
            labelledBy="a-out"
            checked={settings.outboundEnabled}
            onChange={(on) => run(setDirectionEnabled("outbound", on))}
          />
        </Row>
        <Row
          id="a-in"
          title={
            <>
              {t("audio.translateTheirs")} <span className="soon">{t("common.soon")}</span>
            </>
          }
          hint={t("audio.translateTheirsHint")}
        >
          <Switch labelledBy="a-in" checked={false} disabled onChange={() => {}} />
        </Row>
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
