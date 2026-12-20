import { useTranslation } from "react-i18next";
import { Select } from "../../components/ui/Select";
import type { Device, UsedDevice } from "../../ipc/types";
import { deviceOptions, inUseNames, WINDOWS_DEFAULT } from "../devices/deviceOptions";
import { defaultIsCable } from "../devices/outputView";
import { Row } from "./Row";

interface HeadphonesRowProps {
  /** Playback endpoints. */
  render: Device[];
  /** Saved choice; `null` follows Windows. */
  value: string | null;
  /** The headphones a running chain really uses (`devices.inUse.listenOutput`). */
  inUse?: UsedDevice | null;
  onChange: (id: string | null) => void;
}

/**
 * Where the user hears the other person, translated (and the voice try).
 * The virtual cable is where Anyvox speaks to the call: never offered here.
 * The Windows default shows the name of the device it points to.
 */
export function HeadphonesRow({ render, value, inUse = null, onChange }: HeadphonesRowProps) {
  const { t } = useTranslation();
  const options = deviceOptions(render, inUseNames(value, inUse).inUseName, {
    windowsDefault: t("devices.windowsDefault"),
    windowsDefaultNamed: (name) => t("devices.windowsDefaultNamed", { name }),
  });
  const silent = value === null && defaultIsCable(render);
  return (
    <Row
      id="a-head"
      title={t("audio.headphones")}
      hint={t(silent ? "output.defaultIsCable" : "audio.headphonesHint")}
    >
      <Select
        labelledBy="a-head"
        icon="head"
        className="ligne-sel"
        value={value ?? WINDOWS_DEFAULT}
        options={options}
        fallbackLabel={t("audio.headphonesMissing")}
        onChange={(v) => onChange(v === WINDOWS_DEFAULT ? null : v)}
      />
    </Row>
  );
}
