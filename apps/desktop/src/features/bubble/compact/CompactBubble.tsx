import { BubbleActions } from "../BubbleActions";
import type { BubbleContentProps } from "../bubbleContent";
import { CompactLanguages } from "./CompactLanguages";
import { CompactMode } from "./CompactMode";
import { CompactStatus } from "./CompactStatus";
import "./bubble-compact.css";

/**
 * The smallest bubble: state, mode, languages, pause while translating,
 * start or stop, way back.
 * Words are in the hovers. It moves by its state and the room around its
 * buttons.
 */
export function CompactBubble({
  snapshot,
  view,
  languages,
  direction,
  idleStopped,
  opensMain,
}: BubbleContentProps) {
  return (
    <>
      <CompactStatus snapshot={snapshot} view={view} idleStopped={idleStopped} />
      <CompactMode mode={snapshot.mode} translating={snapshot.translationEnabled} />
      <CompactLanguages
        languages={languages}
        direction={direction}
        scope={snapshot.settings.callScope}
        appCapture={snapshot.devices.appCaptureSupported}
      />
      <BubbleActions
        on={snapshot.translationEnabled}
        paused={snapshot.translationPaused}
        opensMain={opensMain}
      />
    </>
  );
}
