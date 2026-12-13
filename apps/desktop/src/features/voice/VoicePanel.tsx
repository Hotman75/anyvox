import { useTranslation } from "react-i18next";
import { Panel } from "../../components/ui/Panel";
import { selectMicrophone } from "../../ipc/devices";
import type { Snapshot } from "../../ipc/types";
import { DeviceLine } from "../devices/DeviceLine";
import { inUseNames } from "../devices/deviceOptions";
import { SpeakOutputField } from "../speak/SpeakOutputField";
import { CableOutputLine } from "./CableOutputLine";

interface VoicePanelProps {
  snapshot: Snapshot;
  /** Translation on (`translationEnabled`): what cannot change until it stops is locked. */
  live: boolean;
  onError: (e: unknown) => void;
  onOpenAudio: () => void;
}

/**
 * "My voice": the microphone, then where its translation goes (the cable in
 * a call; the cable, a device or a file in "speak").
 */
export function VoicePanel({ snapshot, live, onError, onOpenAudio }: VoicePanelProps) {
  const { t } = useTranslation();
  const { settings, devices } = snapshot;
  const mic = inUseNames(settings.microphone, devices.inUse.microphone);
  return (
    <Panel title={t("panels.voice")} icon="mic">
      <DeviceLine
        kind="input"
        label={t("devices.microphone")}
        devices={devices.capture}
        value={settings.microphone}
        inUseName={mic.inUseName}
        usedName={mic.usedName}
        onChange={(id) => selectMicrophone(id).catch(onError)}
      />
      {snapshot.mode === "speak" ? (
        <SpeakOutputField
          settings={settings}
          devices={devices}
          live={live}
          onError={onError}
          onOpenAudio={onOpenAudio}
        />
      ) : (
        <CableOutputLine devices={devices} hint={t("audio.cableHint")} onSetUp={onOpenAudio} />
      )}
    </Panel>
  );
}
