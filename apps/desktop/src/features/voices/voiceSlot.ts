import type { Direction } from "../../ipc/types";

/**
 * Whose translation a voice says: one direction's, or the second person's
 * when two voices are told apart.
 */
export type VoiceSlot = Direction | "second";

/** Direction a slot belongs to: the second person is heard too. */
export const directionOf = (slot: VoiceSlot): Direction => (slot === "second" ? "inbound" : slot);
