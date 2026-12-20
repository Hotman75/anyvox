import type { SelectOption } from "../../components/ui/Select";
import type { Device } from "../../ipc/types";

/** Value of the "Windows default" choice (never a device id). */
export const WINDOWS_DEFAULT = "default";

interface DeviceOptionsText {
  /** "Windows default" */
  windowsDefault: string;
  /** "Windows default · {name}" for a known name. */
  windowsDefaultNamed: (name: string) => string;
}

/**
 * Choices of a device list: the Windows default first, with the real name of
 * the device it points to, then the devices, those made by other programs
 * included (surround sound, noise removal, mixer). The virtual cable is never
 * offered: it is where Anyvox speaks to the call. `inUseName` is the
 * device the engine really uses when following Windows.
 */
export function deviceOptions(
  devices: Device[],
  inUseName: string | null | undefined,
  text: DeviceOptionsText,
): SelectOption[] {
  const offered = devices.filter((d) => d.kind !== "virtual");
  const defaultName = inUseName ?? offered.find((d) => d.isDefault)?.name ?? null;
  return [
    {
      value: WINDOWS_DEFAULT,
      label: defaultName ? text.windowsDefaultNamed(defaultName) : text.windowsDefault,
    },
    ...offered.map((d) => ({ value: d.id, label: d.name })),
  ];
}

/** What a device line says about the device a chain really uses. */
export interface InUseNames {
  /** Name behind "Windows default", when following Windows. */
  inUseName: string | null;
  /** Another device used instead of the chosen one (gone, or the engine fell back). */
  usedName: string | null;
}

/** Reads `inUse` (`devices.inUse.*`) for a line whose saved choice is `value`. */
export function inUseNames(
  value: string | null,
  inUse: { id: string; name: string } | null,
): InUseNames {
  if (!inUse) return { inUseName: null, usedName: null };
  if (value === null) return { inUseName: inUse.name, usedName: null };
  return { inUseName: null, usedName: inUse.id === value ? null : inUse.name };
}
