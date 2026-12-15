import { ModeWindow } from "./features/mode-window/ModeWindow";
import { Onboarding } from "./features/onboarding/Onboarding";
import { TitleBar } from "./features/title-bar/TitleBar";
import { useEngine } from "./state/engine";
import { useStartRefusal } from "./state/useStartRefusal";
import "./features/mode-window/mode-window.css";

/**
 * Main window: the first-use walkthrough until it is finished or skipped,
 * then the current mode. Until the engine answers, only the title bar on the
 * window background: neither screen flashes in for the other.
 */
export function MainWindow() {
  const snapshot = useEngine((s) => s.snapshot);
  useStartRefusal(snapshot !== null);
  if (!snapshot) {
    return (
      <div className="win">
        <TitleBar variant="simple" brand={false} />
        <div className="body" aria-busy="true" />
      </div>
    );
  }
  if (!snapshot.settings.onboardingDone) return <Onboarding snapshot={snapshot} />;
  return <ModeWindow snapshot={snapshot} />;
}
