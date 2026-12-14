import type { BubbleRoom } from "../../ipc/window";

/** Where the bubble's language panel opens. */
export type PanelPlacement = "above" | "below";

/**
 * Under the bubble when `needed` (CSS pixels) fits there, else above it if
 * it fits there; otherwise on the side with more room. Unknown room: under.
 */
export function panelPlacement(room: BubbleRoom | null | undefined, needed: number): PanelPlacement {
  if (!room || room.below >= needed) return "below";
  if (room.above >= needed) return "above";
  return room.above > room.below ? "above" : "below";
}
