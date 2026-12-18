import type { TFunction } from "i18next";
import type { Snapshot } from "../../../ipc/types";
import { formatSeconds, formatTimer } from "../../../lib/duration";
import { formatUsd } from "../../../lib/money";

/** Delay of what is translated: my voice if it is, otherwise what I hear. */
function delayOf({ assembly, outbound, inbound }: Snapshot): number | null {
  const { medianLatencyMs, lastLatencyMs } = assembly.voice ? outbound : inbound;
  return medianLatencyMs ?? lastLatencyMs;
}

/** Hover of the state while translating: time, cost and delay so far. */
export function compactSummary(snapshot: Snapshot, t: TFunction, locale: string): string {
  const delay = delayOf(snapshot);
  return [
    t("call.live"),
    formatTimer(snapshot.translationElapsedMs),
    t("bubble.compact.cost", {
      cost: formatUsd(snapshot.usage.session.costUsdMicros, locale),
    }),
    delay !== null && t("call.delay", { seconds: formatSeconds(delay, locale) }),
  ]
    .filter(Boolean)
    .join(" · ");
}
