import { useTranslation } from "react-i18next";
import { ChoiceField } from "../../components/ui/ChoiceField";
import { setSpeakEchoGuard, setSpeakOutput, setSpeakPlayback } from "../../ipc/speak";
import type { Devices, Settings, SpeakPlayback } from "../../ipc/types";
import { DeviceLine } from "../devices/DeviceLine";
import { inUseNames } from "../devices/deviceOptions";
import { CableOutputLine } from "../voice/CableOutputLine";
import { EchoGuardSwitch } from "./EchoGuardSwitch";
import { cableId, outputChoice, outputFor, type SpeakOutputChoice } from "./speakOutputChoice";
import "./speak.css";

interface SpeakOutputFieldProps {
  settings: Settings;
  devices: Devices;
  /** Translation on (`translationEnabled`): the output and the playback cannot change. */
  live: boolean;
  onError: (e: unknown) => void;
  /** Opens the audio settings (cable set-up). */
  onOpenAudio: () => void;
}

/**
 * Where the "speak" mode's translation goes: the virtual cable, a playback
 * device or a file; then how it plays, and whether the microphone stays
 * open while it does.
 */
export function SpeakOutputField({
  settings,
  devices,
  live,
  onError,
  onOpenAudio,
}: SpeakOutputFieldProps) {
  const { t } = useTranslation();
  const cable = cableId(devices.virtualMic);
  const output = settings.speakOutput;
  const choice = outputChoice(output, cable);
  const locked = t("speak.lockedHint");

  const choose = (next: SpeakOutputChoice) => {
    const sent = outputFor(next, cable);
    if (sent) setSpeakOutput(sent).catch(onError);
  };

  const deviceId = output.kind === "device" ? output.deviceId : null;
  const names = inUseNames(deviceId, devices.inUse.voiceOutput);

  return (
    <>
      <ChoiceField<SpeakOutputChoice>
        label={t("speak.output.label")}
        value={choice}
        onChange={choose}
        hint={t(`speak.output.${choice}Hint`)}
        disabled={live}
        disabledReason={locked}
        options={[
          { value: "cable", label: t("speak.output.cable"), disabled: cable === null },
          { value: "device", label: t("speak.output.device") },
          { value: "file", label: t("speak.output.file") },
        ]}
      />
      {choice === "cable" && (
        <CableOutputLine devices={devices} onSetUp={onOpenAudio} />
      )}
      {choice === "device" && (
        <DeviceLine
          kind="output"
          label={t("speak.outputDevice")}
          devices={devices.render}
          value={deviceId}
          inUseName={names.inUseName}
          usedName={names.usedName}
          disabled={live}
          onChange={(id) => setSpeakOutput({ kind: "device", deviceId: id }).catch(onError)}
        />
      )}
      {choice !== "file" && (
        <ChoiceField<SpeakPlayback>
          label={t("speak.playback.label")}
          value={settings.speakPlayback}
          onChange={(p) => setSpeakPlayback(p).catch(onError)}
          hint={t(`speak.playbackHint.${settings.speakPlayback}`)}
          disabled={live}
          disabledReason={locked}
          options={[
            { value: "continuous", label: t("speak.playback.continuous") },
            { value: "bySentence", label: t("speak.playback.bySentence") },
          ]}
        />
      )}
      {choice === "device" && settings.speakPlayback === "continuous" && (
        <EchoGuardSwitch
          echoGuard={settings.speakEchoGuard}
          onChange={(on) => setSpeakEchoGuard(on).catch(onError)}
        />
      )}
      {choice === "file" && <small className="speak-n">{t("speak.limit")}</small>}
    </>
  );
}
