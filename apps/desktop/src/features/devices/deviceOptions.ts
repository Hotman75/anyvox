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
 * the device it points to, then the physical devices. The virtual cable is
 * never offered: it is where Anyvox speaks to the call. `inUseName` is the
 * device the engine really uses when following Windows.
 */
export function deviceOptions(
  devices: Device[],
  inUseName: string | null | undefined,
  text: DeviceOptionsText,
): SelectOption[] {
  const physical = devices.filter((d) => d.kind === "physical");
  const defaultName = inUseName ?? physical.find((d) => d.isDefault)?.name ?? null;
  return [
    {
      value: WINDOWS_DEFAULT,
      label: defaultName ? text.windowsDefaultNamed(defaultName) : text.windowsDefault,
    },
    ...physical.map((d) => ({ value: d.id, label: d.name })),
  ];
}
