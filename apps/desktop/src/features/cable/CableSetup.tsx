import type { ReactNode } from "react";
import { CablePanel } from "./CablePanel";
import { useCableSetup } from "./useCableSetup";

interface CableSetupProps {
  /** Tells what is missing; pointless once only a restart is left. */
  lead?: ReactNode;
  /** Another way out, on the line of the buttons; shown in any case. */
  more?: ReactNode;
}

/**
 * What installs the missing cable, in short: the main window has little
 * room, Settings > Audio tells the rest. Shown only where it is missing.
 */
export function CableSetup({ lead, more }: CableSetupProps) {
  const setup = useCableSetup();
  return (
    <>
      {setup.status?.presence !== "hidden" && lead}
      <CablePanel setup={setup} more={more} short />
    </>
  );
}
