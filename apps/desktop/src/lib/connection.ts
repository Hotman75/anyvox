import type { Connection, Snapshot } from "../ipc/types";

/** Why translation cannot run; each has its own text and action. */
export type ImpossibleCause =
  | "noKey"
  | "key"
  | "quota"
  | "budget"
  | "settings"
  | "internet"
  | "service"
  | "region"
  | "language";

/**
 * Cause codes of the engine (`UnavailableCause::as_str`) to the causes the
 * interface tells. An unknown code reads as an unreachable service.
 */
const UNAVAILABLE_CAUSES: Record<string, ImpossibleCause> = {
  no_internet: "internet",
  service_unreachable: "service",
  key_missing: "noKey",
  key_rejected: "key",
  quota: "quota",
  budget: "budget",
  region_unsupported: "region",
  language_unsupported: "language",
};

/** Cause told for an unavailable connection whose engine code is `code`. */
export function unavailableCause(code: string | null): ImpossibleCause {
  return (code && UNAVAILABLE_CAUSES[code]) || "service";
}

const RANK: Record<Connection["quality"], number> = { normal: 0, weak: 1, unavailable: 2 };

/**
 * The worse connection of the two directions (outbound first when they are
 * as bad): one direction that cannot translate is enough to tell it.
 */
export function worstConnection(snapshot: Snapshot): Connection {
  const outbound = snapshot.outbound.connection;
  const inbound = snapshot.inbound.connection;
  return RANK[inbound.quality] > RANK[outbound.quality] ? inbound : outbound;
}
