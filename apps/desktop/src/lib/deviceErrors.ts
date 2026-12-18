import type { ErrorCode, Settings, Snapshot } from "../ipc/types";

/** Errors of the audio devices: starting again would most likely fail too. */
const DEVICE_ERRORS: readonly ErrorCode[] = [
  "device_not_found",
  "device_lost",
  "device_unavailable",
  "virtual_mic_missing",
];

/** Whether `code` tells that an audio device is missing or unusable. */
export function isDeviceError(code: ErrorCode): boolean {
  return DEVICE_ERRORS.includes(code);
}

/**
 * Whether choosing other devices makes `code` out of date. Not a missing
 * cable: no choice brings it back.
 */
export function liftedByDeviceChoice(
  code: ErrorCode | null,
  before: Settings | undefined,
  after: Settings,
): boolean {
  if (code === null || before === undefined) return false;
  if (code === "virtual_mic_missing" || !isDeviceError(code)) return false;
  return (
    before.microphone !== after.microphone ||
    before.headphones !== after.headphones ||
    JSON.stringify(before.speakOutput) !== JSON.stringify(after.speakOutput)
  );
}

/** Whether `code` is about a device that the engine finds failing in `snapshot`. */
export function deviceFailing(code: ErrorCode | null, snapshot: Snapshot | null): boolean {
  if (code === null || !isDeviceError(code) || !snapshot) return false;
  return snapshot.outbound.lastError === code || snapshot.inbound.lastError === code;
}

/**
 * Whether the device that `code` tells about works again, or is no longer
 * needed: the engine told it in `before` and no longer does.
 */
export function deviceRecovered(
  code: ErrorCode | null,
  before: Snapshot | null,
  after: Snapshot,
): boolean {
  return deviceFailing(code, before) && !deviceFailing(code, after);
}
