import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Segmented } from "../../components/ui/Segmented";
import { Select } from "../../components/ui/Select";
import { Switch } from "../../components/ui/Switch";
import type { Devices, Settings, SpeakOutput, SpeakPlayback } from "../../ipc/types";
import { deviceOptions, inUseNames, WINDOWS_DEFAULT } from "../devices/deviceOptions";
import {
  cableId,
  outputChoice,
  outputFor,
  type SpeakOutputChoice,
} from "../speak/speakOutputChoice";
import { Row } from "./Row";

interface SpeakOutputRowsProps {
  settings: Settings;
  devices: Devices;
  /** "Speak" is translating: the output and the playback cannot change. */
  locked: boolean;
  onOutput: (output: SpeakOutput) => void;
  onPlayback: (playback: SpeakPlayback) => void;
  onEchoGuard: (echoGuard: boolean) => void;
}

/**
 * Where the "speak" mode's translation goes (the virtual cable, a playback
 * device or a file), then how it plays, and whether the microphone stays
 * open while it does ("I'm listening with headphones", changeable at any
 * time).
 */
export function SpeakOutputRows({
  settings,
  devices,
  locked,
  onOutput,
  onPlayback,
  onEchoGuard,
}: SpeakOutputRowsProps) {
  const { t } = useTranslation();
  const cable = cableId(devices.virtualMic);
  const output = settings.speakOutput;
  const choice = outputChoice(output, cable);
  const lockedHint = t("speak.lockedHint");

  const choose = (next: SpeakOutputChoice) => {
    const sent = outputFor(next, cable);
    if (sent) onOutput(sent);
  };

  const deviceId = output.kind === "device" ? output.deviceId : null;
  const names = inUseNames(deviceId, devices.inUse.voiceOutput);
  const playOptions = deviceOptions(devices.render, names.inUseName, {
    windowsDefault: t("devices.windowsDefault"),
    windowsDefaultNamed: (name) => t("devices.windowsDefaultNamed", { name }),
  });
  const headphones = !settings.speakEchoGuard;

  return (
    <>
      <div className="group">
        <Row
          id="a-speak-out"
          title={t("speak.output.label")}
          hint={locked ? lockedHint : t(`speak.output.${choice}Hint`)}
          hintId="a-speak-out-hint"
        >
          <Segmented<SpeakOutputChoice>
            role="radiogroup"
            labelledBy="a-speak-out"
            describedBy="a-speak-out-hint"
            value={choice}
            onChange={choose}
            disabled={locked}
            options={[
              { value: "cable", label: t("speak.output.cable"), disabled: cable === null },
              { value: "device", label: t("speak.output.device") },
              { value: "file", label: t("speak.output.file") },
            ]}
          />
        </Row>
        {choice === "device" && (
          <Row
            id="a-speak-dev"
            title={t("speak.outputDevice")}
            hint={names.usedName ? t("devices.usedInstead", { name: names.usedName }) : undefined}
          >
            <Select
              labelledBy="a-speak-dev"
              icon="speaker"
              className="ligne-sel"
              value={deviceId ?? WINDOWS_DEFAULT}
              options={playOptions}
              fallbackLabel={t("devices.outputMissing")}
              disabled={locked}
              onChange={(v) =>
                onOutput({ kind: "device", deviceId: v === WINDOWS_DEFAULT ? null : v })
              }
            />
          </Row>
        )}
        {choice !== "file" && (
          <Row
            id="a-speak-play"
            title={t("speak.playback.label")}
            hint={locked ? lockedHint : t(`speak.playbackHint.${settings.speakPlayback}`)}
          >
            <Segmented<SpeakPlayback>
              role="radiogroup"
              labelledBy="a-speak-play"
              className="deux"
              value={settings.speakPlayback}
              onChange={onPlayback}
              disabled={locked}
              options={[
                { value: "continuous", label: t("speak.playback.continuous") },
                { value: "bySentence", label: t("speak.playback.bySentence") },
              ]}
            />
          </Row>
        )}
        {choice === "device" && settings.speakPlayback === "continuous" && (
          <Row
            id="a-speak-echo"
            title={t("speak.echoGuard.label")}
            hint={t(headphones ? "speak.echoGuard.onHint" : "speak.echoGuard.hint")}
          >
            <Switch
              labelledBy="a-speak-echo"
              checked={headphones}
              onChange={(on) => onEchoGuard(!on)}
            />
          </Row>
        )}
      </div>
      {choice === "file" && (
        <Note>
          <p>{t("speak.limit")}</p>
        </Note>
      )}
    </>
  );
}
