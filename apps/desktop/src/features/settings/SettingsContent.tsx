import type { Snapshot } from "../../ipc/types";
import type { SettingsSection } from "../../ipc/window";
import { updateBlock } from "../../lib/updateStatus";
import { TryVoiceSection } from "../try-voice/TryVoiceSection";
import { VoiceSection } from "../voices/VoiceSection";
import { ApiKeySection } from "./ApiKeySection";
import { AudioSection } from "./AudioSection";
import { GeneralSection } from "./GeneralSection";
import { keySwitchBusy } from "./keySwitchBusy";
import { UsageSection } from "./UsageSection";

interface SettingsContentProps {
  section: SettingsSection;
  snapshot: Snapshot;
  onOpen: (section: SettingsSection) => void;
}

/** One section of the settings. */
export function SettingsContent({ section, snapshot, onOpen }: SettingsContentProps) {
  switch (section) {
    case "general":
      return (
        <GeneralSection
          settings={snapshot.settings}
          replayBlocked={snapshot.translationEnabled || snapshot.mode === "tryVoice"}
          updateBlock={updateBlock(snapshot)}
        />
      );
    case "tryVoice":
      return <TryVoiceSection snapshot={snapshot} />;
    case "audio":
      return <AudioSection snapshot={snapshot} />;
    case "voice":
      return (
        <VoiceSection
          snapshot={snapshot}
          onOpenKey={() => onOpen("key")}
          onOpenTryVoice={() => onOpen("tryVoice")}
        />
      );
    case "key":
      return <ApiKeySection keys={snapshot.apiKeys} busy={keySwitchBusy(snapshot)} />;
    case "usage":
      return <UsageSection snapshot={snapshot} onOpenKey={() => onOpen("key")} />;
  }
}
