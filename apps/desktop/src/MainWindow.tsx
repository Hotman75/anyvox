import { ModeWindow } from "./features/mode-window/ModeWindow";
import { Onboarding } from "./features/onboarding/Onboarding";
import { canPostpone, entryStep } from "./features/onboarding/postpone";
import { useOnboardingEntry } from "./features/onboarding/useOnboardingEntry";
import { TitleBar } from "./features/title-bar/TitleBar";
import { useEngine } from "./state/engine";
import { useStartRefusal } from "./state/useStartRefusal";
import "./features/mode-window/mode-window.css";

/**
 * Main window: the first-use walkthrough until it is finished, then the
 * current mode. "Later" puts the walkthrough off until the next start of
 * the app, or until a key is added. Until Rust answers, only the title bar
 * on the window background: neither screen flashes in for the other.
 */
export function MainWindow() {
  const snapshot = useEngine((s) => s.snapshot);
  const unfinished = snapshot !== null && !snapshot.settings.onboardingDone;
  const { entry, postpone } = useOnboardingEntry(unfinished);
  useStartRefusal(snapshot !== null);
  if (!snapshot || (unfinished && entry === null)) {
    return (
      <div className="win">
        <TitleBar variant="simple" brand={false} />
        <div className="body" aria-busy="true" />
      </div>
    );
  }
  if (unfinished && entry !== null && !(entry === "postponed" && canPostpone(snapshot))) {
    return (
      <Onboarding
        snapshot={snapshot}
        initialStep={entryStep(entry, snapshot)}
        onPostpone={postpone}
      />
    );
  }
  return <ModeWindow snapshot={snapshot} />;
}
