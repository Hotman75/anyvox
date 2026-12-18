import { Icon } from "../../components/ui/Icon";
import { hearsOthers } from "../../lib/hearsOthers";
import { BubbleActions } from "./BubbleActions";
import type { BubbleContentProps } from "./bubbleContent";
import { BubbleLanguageButtons } from "./BubbleLanguageButtons";
import { BubbleModes } from "./BubbleModes";
import { BubblePeople } from "./BubblePeople";
import { BubbleStatus } from "./BubbleStatus";

/** The bubble with every control, in words where they help. */
export function FullBubble({
  snapshot,
  view,
  languages,
  direction,
  idleStopped,
  opensMain,
}: BubbleContentProps) {
  return (
    <>
      <span className="grip" data-tauri-drag-region>
        <Icon name="drag" />
      </span>
      <BubbleLanguageButtons languages={languages} direction={direction} />
      <BubbleStatus
        view={view}
        elapsedMs={snapshot.translationElapsedMs}
        idleStopped={idleStopped}
      />
      <BubbleModes
        mode={snapshot.mode === "tryVoice" ? null : snapshot.mode}
        scope={snapshot.settings.callScope}
        appCapture={snapshot.devices.appCaptureSupported}
        translating={snapshot.translationEnabled}
      />
      {hearsOthers(snapshot, snapshot.mode) && (
        <BubblePeople state={snapshot.people} on={snapshot.settings.voicePerPerson} />
      )}
      <BubbleActions on={snapshot.translationEnabled} opensMain={opensMain} />
    </>
  );
}
