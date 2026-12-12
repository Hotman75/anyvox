import { useEffect, useState } from "react";
import {
  onSettingsSection,
  requestedSettingsSection,
  type SettingsSection,
} from "../../ipc/window";
import { useEngine } from "../../state/engine";
import { TitleBar } from "../title-bar/TitleBar";
import { ApiKeySection } from "./ApiKeySection";
import { AudioSection } from "./AudioSection";
import { GeneralSection } from "./GeneralSection";
import { SettingsNav } from "./SettingsNav";
import { visibleSection } from "./sections";
import { UsageSection } from "./UsageSection";
import { SectionError } from "./SectionError";
import "./settings.css";

/** Settings window, opened on `initial` (from `?section=`). */
export function SettingsWindow({ initial }: { initial: string | null }) {
  const snapshot = useEngine((s) => s.snapshot);
  // Engine errors (a lost device, a refused write…) show here too.
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  const [section, setSection] = useState<SettingsSection>(visibleSection(initial));

  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    const show = (s: string) => {
      if (!stopped) setSection(visibleSection(s));
    };
    onSettingsSection(show).then(
      (stop) => {
        if (stopped) {
          stop();
          return;
        }
        unlisten = stop;
        requestedSettingsSection().then(show, () => {});
      },
      () => {
        // No event channel: the window stays on its first section.
      },
    );
    return () => {
      stopped = true;
      unlisten?.();
    };
  }, []);

  return (
    <div className="win reg">
      <TitleBar variant="settings" />
      <div className="cadre">
        <SettingsNav current={section} onSelect={setSection} />
        <main className="contenu">
          <SectionError code={lastError} onDismiss={() => setError(null)} />
          {snapshot && section === "general" && <GeneralSection settings={snapshot.settings} />}
          {snapshot && section === "audio" && <AudioSection snapshot={snapshot} />}
          {snapshot && section === "key" && <ApiKeySection present={snapshot.apiKeyPresent} />}
          {snapshot && section === "usage" && <UsageSection usage={snapshot.usage} />}
        </main>
      </div>
    </div>
  );
}
