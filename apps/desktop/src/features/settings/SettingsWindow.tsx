import { useLayoutEffect, useRef } from "react";
import { currentError } from "../../lib/currentError";
import { updateBlock } from "../../lib/updateStatus";
import { useEngine } from "../../state/engine";
import { TitleBar } from "../title-bar/TitleBar";
import { ApiKeySection } from "./ApiKeySection";
import { keySwitchBusy } from "./keySwitchBusy";
import { AudioSection } from "./AudioSection";
import { GeneralSection } from "./GeneralSection";
import { TryVoiceSection } from "../try-voice/TryVoiceSection";
import { VoiceSection } from "../voices/VoiceSection";
import { SettingsNav } from "./SettingsNav";
import { UsageSection } from "./UsageSection";
import { SectionError } from "./SectionError";
import { useResumeShortcut } from "./useResumeShortcut";
import { useSettingsSection } from "./useSettingsSection";
import "./settings.css";

/** Settings window, opened on `initial` (from `?section=`). */
export function SettingsWindow({ initial }: { initial: string | null }) {
  const snapshot = useEngine((s) => s.snapshot);
  // Engine errors (a lost device, a refused write…) show here too.
  const lastError = useEngine(currentError);
  const setError = useEngine((s) => s.setError);
  const [section, setSection] = useSettingsSection(initial);
  useResumeShortcut();
  const content = useRef<HTMLElement>(null);

  // Each section opens at its top: the scroll of the one left behind does
  // not carry over (before paint, so it never shows mid-way).
  useLayoutEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [section]);

  return (
    <div className="win reg">
      <TitleBar variant="settings" />
      <div className="cadre">
        <SettingsNav current={section} onSelect={setSection} />
        <main className="contenu" ref={content}>
          <SectionError code={lastError} onDismiss={() => setError(null)} />
          {snapshot && section === "general" && (
            <GeneralSection
              settings={snapshot.settings}
              replayBlocked={snapshot.translationEnabled || snapshot.mode === "tryVoice"}
              updateBlock={updateBlock(snapshot)}
            />
          )}
          {snapshot && section === "tryVoice" && <TryVoiceSection snapshot={snapshot} />}
          {snapshot && section === "audio" && <AudioSection snapshot={snapshot} />}
          {snapshot && section === "voice" && (
            <VoiceSection
              snapshot={snapshot}
              onOpenKey={() => setSection("key")}
              onOpenTryVoice={() => setSection("tryVoice")}
            />
          )}
          {snapshot && section === "key" && (
            <ApiKeySection
              keys={snapshot.apiKeys}
              busy={keySwitchBusy(snapshot)}
            />
          )}
          {snapshot && section === "usage" && (
            <UsageSection snapshot={snapshot} onOpenKey={() => setSection("key")} />
          )}
        </main>
      </div>
    </div>
  );
}
