import type { ErrorCode } from "../ipc/types";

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
