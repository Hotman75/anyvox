import type { Device, Snapshot, UsedDevice } from "../../ipc/types";
import { cableId } from "../speak/speakOutputChoice";

/** Modes whose sound goes out through one output of the user's. */
export type OutputMode = "listen" | "speak";

/** What was asked for and is not used. */
export type ReplacedOutput = "cable" | "device";

/** Where the translation of a mode really goes. */
export type OutputView =
  | { kind: "file" }
  | { kind: "windowsDefault"; name: string }
  | { kind: "device"; name: string }
  | { kind: "cable"; name: string }
  /** Another device than the chosen one. */
  | { kind: "instead"; name: string; of: ReplacedOutput }
  /** The chosen device is not connected, and nothing replaces it. */
  | { kind: "missing" }
  /** Windows plays to the virtual cable by default: never listened to. */
  | { kind: "defaultIsCable" }
  /** No device to play on. */
  | { kind: "none" };

/** Whether Windows plays to the virtual cable by default. */
export function defaultIsCable(render: Device[]): boolean {
  return render.some((d) => d.isDefault && d.kind === "virtual");
}

/**
 * Device a mode that is not the engine's would use, by the engine's own
 * rules (`resolve_headphones`, `resolve_speak_output`): the chosen one
 * while connected, else the Windows default. The virtual cable only serves to speak, when chosen.
 */
function expectedDevice(
  mode: OutputMode,
  render: Device[],
  chosen: string | null,
  cable: string | null,
): UsedDevice | null {
  const cableChosen = mode === "speak" && chosen === cable;
  const usable = render.filter((d) => d.id !== cable || cableChosen);
  return (
    usable.find((d) => d.id === chosen) ??
    usable.find((d) => d.isDefault && d.kind !== "virtual") ??
    null
  );
}

/**
 * Output of `mode`. For the engine's current mode, the device is the one
 * the engine says it uses, whatever was chosen.
 */
export function outputView(snapshot: Snapshot, mode: OutputMode): OutputView {
  const { settings, devices } = snapshot;
  if (mode === "speak" && settings.speakOutput.kind === "file") return { kind: "file" };
  const chosen =
    mode === "listen"
      ? settings.headphones
      : settings.speakOutput.kind === "device"
        ? settings.speakOutput.deviceId
        : null;
  const cable = cableId(devices.virtualMic);
  const inUse = mode === "listen" ? devices.inUse.listenOutput : devices.inUse.voiceOutput;
  const used =
    snapshot.mode === mode ? inUse : expectedDevice(mode, devices.render, chosen, cable);

  if (!used) {
    const gone = chosen !== null && !devices.render.some((d) => d.id === chosen);
    if (gone) return { kind: "missing" };
    return { kind: defaultIsCable(devices.render) ? "defaultIsCable" : "none" };
  }
  const { id, name } = used;
  if (chosen !== null && id !== chosen) {
    return { kind: "instead", name, of: chosen === cable ? "cable" : "device" };
  }
  if (id === cable) return { kind: "cable", name };
  return { kind: chosen === null ? "windowsDefault" : "device", name };
}
