import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Select } from "../../components/ui/Select";
import { Switch } from "../../components/ui/Switch";
import { selectCallApp, selectHeadphones, selectMicrophone } from "../../ipc/devices";
import { setOriginalVolume } from "../../ipc/listen";
import { setSpeakerMode, setTranslationVolume } from "../../ipc/settings";
import { setSpeakEchoGuard, setSpeakOutput, setSpeakPlayback } from "../../ipc/speak";
import type { Snapshot } from "../../ipc/types";
import { translates } from "../../lib/callScope";
import { CableSteps } from "../cable/CableSteps";
import { SubtitleRows } from "../subtitles/SubtitleRows";
import { ReceivedAsRow } from "../text-panel/ReceivedAsRow";
import { TypedWindowRow } from "../typed-text/TypedWindowRow";
import { deviceOptions, inUseNames, WINDOWS_DEFAULT } from "../devices/deviceOptions";
import { CableGuide } from "./CableGuide";
import { CallAppNotes } from "./CallAppNotes";
import { CallAppRow } from "./CallAppRow";
import { HeadphonesRow } from "./HeadphonesRow";
import { ListenVolumeRow } from "./ListenVolumeRow";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { SpeakOutputRows } from "./SpeakOutputRows";
import { TranslationVolumeRow } from "./TranslationVolumeRow";
import { useReportError } from "./useReportError";

/**
 * Microphone, headphones (each named, the Windows default included),
 * virtual cable state; the Call mode's application (offered first when
 * Start asks which one) and speaker mode; where the Speak mode's
 * translation goes; the volumes of the translation and of the original.
 * Who is translated is chosen in the main window and the bubble.
 */
export function AudioSection({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  const [guide, setGuide] = useState(false);
  const { devices, settings } = snapshot;
  const cable = devices.virtualMic;
  const appCapture = devices.appCaptureSupported;
  const theirs = translates(settings.callScope, "theirs");

  // The cable is where Anyvox speaks: it is never offered as the microphone.
  const micOptions = deviceOptions(
    devices.capture,
    inUseNames(settings.microphone, devices.inUse.microphone).inUseName,
    {
      windowsDefault: t("devices.windowsDefault"),
      windowsDefaultNamed: (name) => t("devices.windowsDefaultNamed", { name }),
    },
  );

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
            value={settings.microphone ?? WINDOWS_DEFAULT}
            options={micOptions}
            fallbackLabel={t("audio.microphoneMissing")}
            onChange={(v) => run(selectMicrophone(v === WINDOWS_DEFAULT ? null : v))}
          />
        </Row>
        <HeadphonesRow
          render={devices.render}
          value={settings.headphones}
          inUse={devices.inUse.listenOutput}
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
      {cable.status !== "ready" ? (
        <CableSteps guide={guide} framed />
      ) : (
        guide && <CableGuide from="select" />
      )}

      <h2>{t("text.section")}</h2>
      <div className="group">
        <ReceivedAsRow settings={settings} run={run} />
        <SubtitleRows settings={settings} run={run} />
        <TypedWindowRow run={run} />
      </div>

      <h2>{t("audio.callMode")}</h2>
      <div className="group">
        <CallAppRow
          apps={devices.apps}
          supported={appCapture}
          value={settings.callApp}
          onChange={(id) => run(selectCallApp(id))}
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

      <h2>{t("audio.speakMode")}</h2>
      <SpeakOutputRows
        settings={settings}
        devices={devices}
        locked={snapshot.mode === "speak" && snapshot.translationEnabled}
        onOutput={(output) => run(setSpeakOutput(output))}
        onPlayback={(playback) => run(setSpeakPlayback(playback))}
        onEchoGuard={(on) => run(setSpeakEchoGuard(on))}
      />

      <h2>{t("audio.volumes")}</h2>
      <div className="group">
        <TranslationVolumeRow
          percent={settings.translationVolume}
          onChange={(percent) => run(setTranslationVolume(percent))}
        />
        <ListenVolumeRow
          percent={settings.originalVolume}
          onChange={(percent) => run(setOriginalVolume(percent))}
        />
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
