import { Note } from "../../components/ui/Note";
import { CableGuide } from "../settings/CableGuide";
import { CablePanel } from "./CablePanel";
import { useCableSetup } from "./useCableSetup";

interface CableStepsProps {
  /** Whether the written steps are open. */
  guide: boolean;
  /** In a band of its own, where nothing around tells what is missing. */
  framed?: boolean;
}

/**
 * What installs the missing cable, then the written steps, which start from
 * where the cable stands.
 */
export function CableSteps({ guide, framed = false }: CableStepsProps) {
  const setup = useCableSetup();
  const presence = setup.status?.presence;
  const panel = <CablePanel setup={setup} />;
  const empty = !presence || presence === "ready";
  return (
    <>
      {framed && !empty ? <Note className="cable-frame">{panel}</Note> : panel}
      {guide && <CableGuide from={presence === "hidden" ? "restart" : "install"} />}
    </>
  );
}
