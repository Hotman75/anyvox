import { useEngine } from "../../state/engine";
import { TitleBar } from "../title-bar/TitleBar";
import { ApiKeySection } from "./ApiKeySection";
import { keySwitchBusy } from "./keySwitchBusy";
import { AudioSection } from "./AudioSection";
import { GeneralSection } from "./GeneralSection";
import { TryVoiceSection } from "../try-voice/TryVoiceSection";
import { SettingsNav } from "./SettingsNav";
import { UsageSection } from "./UsageSection";
import { SectionError } from "./SectionError";
import { useSettingsSection } from "./useSettingsSection";
import "./settings.css";

/** Settings window, opened on `initial` (from `?section=`). */
export function SettingsWindow({ initial }: { initial: string | null }) {
  const snapshot = useEngine((s) => s.snapshot);
  // Engine errors (a lost device, a refused write…) show here too.
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  const [section, setSection] = useSettingsSection(initial);

  return (
    <div className="win reg">
      <TitleBar variant="settings" />
      <div className="cadre">
        <SettingsNav current={section} onSelect={setSection} />
        <main className="contenu">
          <SectionError code={lastError} onDismiss={() => setError(null)} />
          {snapshot && section === "general" && (
            <GeneralSection
              settings={snapshot.settings}
              replayBlocked={snapshot.translationEnabled || snapshot.mode === "tryVoice"}
            />
          )}
          {snapshot && section === "tryVoice" && <TryVoiceSection snapshot={snapshot} />}
          {snapshot && section === "audio" && <AudioSection snapshot={snapshot} />}
          {snapshot && section === "key" && (
            <ApiKeySection
              keys={snapshot.apiKeys}
              busy={keySwitchBusy(snapshot)}
            />
          )}
          {snapshot && section === "usage" && <UsageSection usage={snapshot.usage} />}
        </main>
      </div>
    </div>
  );
}
