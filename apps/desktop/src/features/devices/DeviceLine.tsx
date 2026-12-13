import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Select } from "../../components/ui/Select";
import type { Device } from "../../ipc/types";
import { deviceOptions, WINDOWS_DEFAULT } from "./deviceOptions";
import "./devices.css";

interface DeviceLineProps {
  /** Microphone side or sound output side. */
  kind: "input" | "output";
  /** Name of the line ("Microphone", "Headphones"…). */
  label: string;
  /** Capture endpoints for an input, playback endpoints for an output. */
  devices: Device[];
  /** Saved choice; `null` follows Windows. */
  value: string | null;
  /** Name of the device the engine really uses (`devices.inUse`). */
  inUseName?: string | null;
  /** Another device the engine uses instead of the chosen one. */
  usedName?: string | null;
  onChange: (id: string | null) => void;
  disabled?: boolean;
  /** Why it is off, shown under the line. */
  disabledReason?: string;
}

/**
 * Input or output device of a mode. Always shows a name: "Windows default ·
 * <real name>" or the chosen device, never a term to guess. Changeable while
 * translating.
 */
export function DeviceLine({
  kind,
  label,
  devices,
  value,
  inUseName,
  usedName,
  onChange,
  disabled = false,
  disabledReason,
}: DeviceLineProps) {
  const { t } = useTranslation();
  const labelId = useId();
  const noteId = useId();
  const usedId = useId();
  const options = deviceOptions(devices, inUseName, {
    windowsDefault: t("devices.windowsDefault"),
    windowsDefaultNamed: (name) => t("devices.windowsDefaultNamed", { name }),
  });
  return (
    <div className="devline">
      <div className="devline-l" id={labelId}>
        {label}
      </div>
      <Select
        labelledBy={labelId}
        icon={kind === "input" ? "mic" : "head"}
        value={value ?? WINDOWS_DEFAULT}
        options={options}
        fallbackLabel={t(kind === "input" ? "devices.inputMissing" : "devices.outputMissing")}
        disabled={disabled}
        describedBy={
          [disabled && disabledReason ? noteId : "", usedName ? usedId : ""]
            .filter(Boolean)
            .join(" ") || undefined
        }
        onChange={(v) => onChange(v === WINDOWS_DEFAULT ? null : v)}
      />
      {usedName && (
        <small id={usedId} className="devline-n">
          {t("devices.usedInstead", { name: usedName })}
        </small>
      )}
      {disabled && disabledReason && (
        <small id={noteId} className="devline-n">
          {disabledReason}
        </small>
      )}
    </div>
  );
}
