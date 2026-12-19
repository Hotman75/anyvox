import { useEffect, useRef } from "react";
import { ModeWindow } from "./features/mode-window/ModeWindow";
import { Onboarding } from "./features/onboarding/Onboarding";
import { canPostpone, entryStep } from "./features/onboarding/postpone";
import { useOnboardingEntry } from "./features/onboarding/useOnboardingEntry";
import { SettingsPage } from "./features/settings/SettingsPage";
import { useResumeShortcut } from "./features/settings/useResumeShortcut";
import { useSettingsRequests } from "./features/settings/useSettingsRequests";
import { TitleBar } from "./features/title-bar/TitleBar";
import { useEngine } from "./state/engine";
import { useSettingsPage } from "./state/settingsPage";
import { useStartRefusal } from "./state/useStartRefusal";
import { useSquareWhenFilled } from "./theme/useSquareWhenFilled";
import "./features/mode-window/mode-window.css";

/**
 * Main window: the first-use walkthrough until it is finished, then the
 * current mode; the settings take their place while they are open. "Later"
 * puts the walkthrough off until the next start of the app, or until a key
 * is added. Until Rust answers, only the title bar on the window
 * background: neither screen flashes in for the other.
 */
export function MainWindow() {
  const snapshot = useEngine((s) => s.snapshot);
  const page = useSettingsPage((s) => s.page);
  const settingsOpen = page !== null;
  const unfinished = snapshot !== null && !snapshot.settings.onboardingDone;
  const { entry, postpone } = useOnboardingEntry(unfinished, settingsOpen);
  useStartRefusal(snapshot !== null);
  useResumeShortcut();
  useSettingsRequests();
  useFocusAfterSettings(settingsOpen);
  useSquareWhenFilled();

  if (!snapshot) return <Waiting />;
  const walkthrough =
    unfinished && entry !== null && !(entry === "postponed" && canPostpone(snapshot));
  return (
    <>
      {page !== null && <SettingsPage page={page} snapshot={snapshot} />}
      {walkthrough ? (
        // Kept behind the settings: the step under way is not lost.
        <div className={settingsOpen ? undefined : "calque"} hidden={settingsOpen}>
          <Onboarding
            key={entry}
            snapshot={snapshot}
            initialStep={entryStep(entry, snapshot)}
            onPostpone={postpone}
          />
        </div>
      ) : settingsOpen ? null : unfinished && entry === null ? (
        <Waiting />
      ) : (
        <ModeWindow snapshot={snapshot} />
      )}
    </>
  );
}

function Waiting() {
  return (
    <div className="win">
      <TitleBar variant="simple" brand={false} />
      <div className="body" aria-busy="true" />
    </div>
  );
}

/** Once the settings close, the keyboard goes on from the gear. */
function useFocusAfterSettings(open: boolean) {
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current && !open) document.querySelector<HTMLElement>(".tb .gear")?.focus();
    opened.current = open;
  }, [open]);
}
