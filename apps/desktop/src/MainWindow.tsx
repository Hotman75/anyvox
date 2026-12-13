import { CallWindow } from "./features/call/CallWindow";
import { ListenWindow } from "./features/listen/ListenWindow";
import { Onboarding } from "./features/onboarding/Onboarding";
import { TitleBar } from "./features/title-bar/TitleBar";
import { useEngine } from "./state/engine";
import "./features/call/call.css";

/**
 * Main window: the first-use walkthrough until it is finished or skipped,
 * then the call, or the "listen" mode when chosen. Until the engine answers, only the title bar on the window
 * background: neither screen flashes in for the other.
 */
export function MainWindow() {
  const snapshot = useEngine((s) => s.snapshot);
  if (!snapshot) {
    return (
      <div className="win">
        <TitleBar variant="simple" brand={false} />
        <div className="body" aria-busy="true" />
      </div>
    );
  }
  if (!snapshot.settings.onboardingDone) return <Onboarding snapshot={snapshot} />;
  if (snapshot.mode === "listen") return <ListenWindow />;
  return <CallWindow />;
}
