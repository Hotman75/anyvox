import { Icon } from "../../components/ui/Icon";
import { BubbleActions } from "./BubbleActions";
import type { BubbleContentProps } from "./bubbleContent";
import { BubbleLanguageButtons } from "./BubbleLanguageButtons";
import { BubbleModes } from "./BubbleModes";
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
      <BubbleStatus snapshot={snapshot} view={view} idleStopped={idleStopped} />
      <BubbleModes
        mode={snapshot.mode === "tryVoice" ? null : snapshot.mode}
        scope={snapshot.settings.callScope}
        appCapture={snapshot.devices.appCaptureSupported}
        translating={snapshot.translationEnabled}
      />
      <BubbleActions
        on={snapshot.translationEnabled}
        paused={snapshot.translationPaused}
        opensMain={opensMain}
      />
    </>
  );
}
