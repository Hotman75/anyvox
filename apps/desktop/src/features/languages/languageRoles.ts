import type { Direction, LanguagePair } from "../../ipc/types";

type Side = keyof LanguagePair;

/** What the two languages are for: a pair, or the direction of one mode. */
export type LanguageRoles = "pair" | "listen" | "speak";

/** Roles for a mode that translates `direction` only (`null`: both ways). */
export function rolesOf(direction: Direction | null): LanguageRoles {
  if (direction === null) return "pair";
  return direction === "inbound" ? "listen" : "speak";
}

interface RolesView {
  /** Sides in the order shown: the language heard comes first. */
  order: readonly [Side, Side];
  labels: Record<Side, string>;
}

/**
 * How each mode shows the pair. Listen translates the other language into
 * mine, Speak mine into the other; the saved pair is the same everywhere.
 */
export const LANGUAGE_ROLES: Record<LanguageRoles, RolesView> = {
  pair: {
    order: ["mine", "theirs"],
    labels: { mine: "languages.mine", theirs: "languages.theirs" },
  },
  listen: {
    order: ["theirs", "mine"],
    labels: { theirs: "languages.heard", mine: "languages.into" },
  },
  speak: {
    order: ["mine", "theirs"],
    labels: { mine: "languages.spoken", theirs: "languages.into" },
  },
};
