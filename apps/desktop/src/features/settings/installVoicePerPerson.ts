import { errorCode } from "../../ipc/errors";
import { installSeparation } from "../../ipc/separation";

/** Pressed twice: the download under way tells the rest. */
export const installVoicePerPerson = () =>
  installSeparation().catch((e: unknown) => {
    if (errorCode(e) !== "separation_busy") throw e;
  });
