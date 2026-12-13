import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Select } from "../../components/ui/Select";
import { Switch } from "../../components/ui/Switch";
import { selectCallApp, selectHeadphones, selectMicrophone } from "../../ipc/devices";
import { setCallScope } from "../../ipc/engine";
import { setOriginalVolume } from "../../ipc/listen";
import { setSpeakerMode, setTranslationVolume } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { type CallSide, scopeWith, translates } from "../../lib/callScope";
import { CableGuide } from "./CableGuide";
import { CallAppNotes } from "./CallAppNotes";
import { CallAppRow } from "./CallAppRow";
import { HeadphonesRow } from "./HeadphonesRow";
import { ListenVolumeRow } from "./ListenVolumeRow";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { TranslationVolumeRow } from "./TranslationVolumeRow";
import { useReportError } from "./useReportError";

const DEFAULT = "default";

/**
 * Microphone, headphones, virtual cable state, and the Call mode: both
 * directions, the call application, the translation volume and the
 * speaker mode; the "listen" mode's volume of the original.
 */
export function AudioSection({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  const [guide, setGuide] = useState(false);
  const { devices, settings } = snapshot;
  const cable = devices.virtualMic;
  const appCapture = devices.appCaptureSupported;
  const scope = settings.callScope;
  const theirs = translates(scope, "theirs");
  // A call translates at least one side: the last side on cannot be switched off.
  const lastOn = (side: CallSide) => scopeWith(scope, side, false) === null;
  const switchSide = (side: CallSide, on: boolean) => {
    const next = scopeWith(scope, side, on);
    if (next) run(setCallScope(next));
  };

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
        <HeadphonesRow
          render={devices.render}
          value={settings.headphones}
          onChange={(id) => run(selectHeadphones(id))}
        />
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
            checked={translates(scope, "mine")}
            disabled={lastOn("mine")}
            onChange={(on) => switchSide("mine", on)}
          />
        </Row>
        <Row id="a-in" title={t("audio.translateTheirs")} hint={t("audio.translateTheirsHint")}>
          <Switch
            labelledBy="a-in"
            checked={appCapture && theirs}
            disabled={!appCapture || lastOn("theirs")}
            onChange={(on) => switchSide("theirs", on)}
          />
        </Row>
        <CallAppRow
          apps={devices.apps}
          supported={appCapture}
          value={settings.callApp}
          onChange={(id) => run(selectCallApp(id))}
        />
        <TranslationVolumeRow
          percent={settings.translationVolume}
          onChange={(percent) => run(setTranslationVolume(percent))}
        />
        <Row id="a-hp" title={t("audio.speakerMode")} hint={t("audio.speakerModeHint")}>
          <Switch
            labelledBy="a-hp"
            checked={settings.speakerMode}
            onChange={(on) => run(setSpeakerMode(on))}
          />
        </Row>
      </div>
      <CallAppNotes supported={appCapture} inboundEnabled={theirs} />

      <h2>{t("audio.listenMode")}</h2>
      <div className="group">
        <ListenVolumeRow
          percent={settings.originalVolume}
          onChange={(percent) => run(setOriginalVolume(percent))}
        />
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
