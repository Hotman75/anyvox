import type { Connection, Snapshot } from "../ipc/types";

/** Why translation cannot run; each has its own text and action. */
export type ImpossibleCause =
  | "noKey"
  | "key"
  | "verification"
  | "billing"
  | "quota"
  | "budget"
  | "settings"
  | "internet"
  | "service"
  | "region"
  | "model"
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
  verification_required: "verification",
  billing_stopped: "billing",
  quota: "quota",
  budget: "budget",
  region_unsupported: "region",
  model_unavailable: "model",
  language_unsupported: "language",
};

/** Cause told for an unavailable connection whose engine code is `code`. */
export function unavailableCause(code: string | null): ImpossibleCause {
  return (code && UNAVAILABLE_CAUSES[code]) || "service";
}

/**
 * Why translation goes on but badly. `original`: the original voice plays
 * while a session is awaited.
 */
export type WeakCause = "slow" | "network" | "overloaded" | "original";

/** What a running translation tells about itself. */
export type LiveConnection = "ok" | "connecting" | WeakCause;

/** The worst comes last. */
const LIVE_ORDER: LiveConnection[] = ["ok", "connecting", "slow", "network", "overloaded", "original"];

/** The worse of two live connections. */
export function worseLive(a: LiveConnection, b: LiveConnection): LiveConnection {
  return LIVE_ORDER.indexOf(b) > LIVE_ORDER.indexOf(a) ? b : a;
}

/** Whether `connection` calls for a warning. */
export function isWeak(connection: LiveConnection): connection is WeakCause {
  return connection !== "ok" && connection !== "connecting";
}

/** Cause told for a weak connection whose engine code is `code` (unknown: slow). */
export function weakCause(code: string | null): WeakCause {
  return code === "network" || code === "overloaded" ? code : "slow";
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
