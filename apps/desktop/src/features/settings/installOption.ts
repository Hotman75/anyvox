import { errorCode } from "../../ipc/errors";
import { installSeparation } from "../../ipc/separation";
import type { VoiceOption } from "../../ipc/types";

/** Pressed twice: the download under way tells the rest. */
export const installOption = (option: VoiceOption) =>
  installSeparation(option).catch((e: unknown) => {
    if (errorCode(e) !== "separation_busy") throw e;
  });
