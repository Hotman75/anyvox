import type { Direction } from "../../ipc/types";

/** One of the people heard, when each has a voice; counts from 0. */
export type PersonSlot = `person${number}`;

/**
 * Whose translation a voice says: one direction's, the second person's when
 * two voices are told apart, or one of the people heard.
 */
export type VoiceSlot = Direction | "second" | PersonSlot;

/** Direction a slot belongs to: the other people are heard too. */
export const directionOf = (slot: VoiceSlot): Direction =>
  slot === "outbound" ? "outbound" : "inbound";
