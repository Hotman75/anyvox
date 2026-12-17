import type { ErrorCode, Settings } from "../ipc/types";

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
