import type { Assembly, ErrorCode } from "../ipc/types";
import { type ImpossibleCause, type LiveConnection, worseLive } from "./connection";
import { type LaneInput, type LaneView, laneView } from "./laneView";
import { causeShowsError, type RetryCause, retryShowsError } from "./viewCauses";

/** Remarks shown next to the start button, when one lane waits. */
export type ModeNote = "listenWaitsForApp" | "listenUnsupported";

/** What a whole mode shows, from the views of the lanes its assembly runs. */
export type ModeView =
  | { kind: "needsLanguages" }
  | { kind: "needsApp" }
  | { kind: "unsupported" }
  | { kind: "off"; notes: ModeNote[] }
  | { kind: "impossible"; cause: ImpossibleCause; on: boolean }
  | {
      kind: "live";
      connection: LiveConnection;
      retry: RetryCause | null;
      notes: ModeNote[];
    };

/**
 * Combines the lanes of `assembly`. A mode with both lanes does not wait for
 * the listen lane's missing application: the voice goes, a note says the
 * listening waits. A mode with the listen lane alone waits for it.
 */
export function modeView(assembly: Assembly, input: LaneInput): ModeView {
  const lanes: LaneView[] = [laneView("voice", assembly, input), laneView("listen", assembly, input)];
  const present = lanes.filter((l) => l.kind !== "absent");
  const both = present.length > 1;
  const notes: ModeNote[] = [];

  // Prerequisites shared by every lane come first.
  const impossible = present.find((l) => l.kind === "impossible");
  if (impossible?.kind === "impossible") return impossible;
  if (present.some((l) => l.kind === "needsLanguages")) return { kind: "needsLanguages" };

  const listen = lanes[1]!;
  if (listen.kind === "needsApp" || listen.kind === "unsupported") {
    if (!both) {
      // Windows cannot capture an app: nothing will ever run, even when on
      // (the start bar still offers to stop then).
      if (listen.kind === "unsupported") return { kind: "unsupported" };
      // Switched on all the same: keep a way to stop.
      if (input.translationEnabled) return { kind: "live", connection: "connecting", retry: null, notes };
      return { kind: "needsApp" };
    }
    notes.push(listen.kind === "needsApp" ? "listenWaitsForApp" : "listenUnsupported");
  }

  const live = present.filter((l) => l.kind === "live");
  if (live.length === 0) return { kind: "off", notes };
  let connection: LiveConnection = "ok";
  let retry: RetryCause | null = null;
  for (const l of live) {
    if (l.kind !== "live") continue;
    connection = worseLive(connection, l.connection);
    retry ??= l.retry;
  }
  return { kind: "live", connection, retry, notes };
}

/** Whether `view` already tells what `code` says (cause card or retry line). */
export function modeShowsError(view: ModeView, code: ErrorCode): boolean {
  if (view.kind === "impossible") return causeShowsError(view.cause, code);
  if (view.kind === "live" && view.retry) return retryShowsError(view.retry, code);
  return false;
}
