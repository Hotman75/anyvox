import type { ReactNode } from "react";
import { CablePanel } from "./CablePanel";
import { useCableSetup } from "./useCableSetup";

/** What installs the missing cable, alone. Shown only where it is missing. */
export function CableSetup({ more }: { more?: ReactNode }) {
  return <CablePanel setup={useCableSetup()} more={more} />;
}
