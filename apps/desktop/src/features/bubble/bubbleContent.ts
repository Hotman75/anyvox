import type { Direction, Snapshot } from "../../ipc/types";
import type { BubbleView } from "./bubbleView";
import type { BubbleLanguages } from "./useBubbleLanguages";

/** What each look of the bubble (full or compact) is given to show. */
export interface BubbleContentProps {
  snapshot: Snapshot;
  view: BubbleView;
  languages: BubbleLanguages;
  /** The one way the mode translates; `null` in a call. */
  direction: Direction | null;
  /** The engine stopped by itself after a long silence. */
  idleStopped: boolean;
  /** Nothing can start from here: the main button opens the main window. */
  opensMain: boolean;
}
