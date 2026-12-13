import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import type { Devices } from "../../ipc/types";
import "../devices/devices.css";
import "./voice.css";

interface CableOutputLineProps {
  devices: Devices;
  /** Hint under the name (where to choose the cable); none when said above. */
  hint?: string;
  /** Opens the audio settings, where the cable is set up. */
  onSetUp: () => void;
}

/**
 * Where the translated voice goes in a call: the virtual cable, named, not
 * chosen here (the call app takes it as its microphone). When it is
 * missing, says so and leads to its set-up.
 */
export function CableOutputLine({ devices, hint, onSetUp }: CableOutputLineProps) {
  const { t } = useTranslation();
  const labelId = useId();
  const mic = devices.virtualMic;
  if (mic.status !== "ready") {
    return (
      <Note tone="warn" className="cable-missing">
        <p>{t("voice.cableMissing")}</p>
        <button type="button" className="lien" onClick={onSetUp}>
          {t("voice.cableSetUp")}
        </button>
      </Note>
    );
  }
  const name =
    devices.inUse.voiceOutput?.name ??
    devices.render.find((d) => d.id === mic.renderDevice)?.name ??
    null;
  return (
    <div className="devline">
      <div className="devline-l" id={labelId}>
        {t("devices.output")}
      </div>
      <div className="cableline" role="group" aria-labelledby={labelId}>
        <Icon name="cable" />
        <span>{name ? t("voice.cable", { name }) : t("voice.cableUnnamed")}</span>
      </div>
      {hint && <small className="devline-n">{hint}</small>}
    </div>
  );
}
