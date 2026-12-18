import type { ErrorCode, People, Snapshot } from "../../ipc/types";
import { isDeviceError } from "../../lib/deviceErrors";
import { type ModeNote, type ModeView, modeShowsError } from "../../lib/modeView";

/** A problem the main window tells in a message, told by the bubble as a sign. */
export type BubbleNotice =
  | { kind: "error"; code: ErrorCode }
  | { kind: "note"; note: ModeNote }
  /** "One voice per person" gave up. */
  | { kind: "oneVoice"; reason: NonNullable<People["fallback"]> };

/** Errors the bubble shows or handles in another way. */
const HANDLED_APART: readonly ErrorCode[] = ["idle_stopped", "recording_pending"];

/** Why translation stopped or does not start: told until it starts again. */
const LASTING: readonly ErrorCode[] = ["budget_reached"];

/**
 * Whether `code` is told by the bubble for a while only: nothing says when
 * it is over, and the bubble has no room to close a message.
 */
export function isPassing(code: ErrorCode | null): boolean {
  return (
    code !== null &&
    !isDeviceError(code) &&
    !HANDLED_APART.includes(code) &&
    !LASTING.includes(code)
  );
}

/**
 * Whether `notice` comes before a slow connection or speech left
 * untranslated: the missing application does not, as it may last.
 */
export function isUrgent(notice: BubbleNotice): boolean {
  return notice.kind === "error" && notice.code !== "app_not_found";
}

/** Whether sound cannot be heard or sent: worth more than a warning. */
export function isSevere(notice: BubbleNotice): boolean {
  return notice.kind === "error" && isDeviceError(notice.code);
}

/**
 * The audio device that fails now. While translating, the engine tells it
 * for as long as it lasts, even to a bubble opened afterwards; otherwise the
 * last error told is all there is.
 */
function deviceError(snapshot: Snapshot, error: ErrorCode | null): ErrorCode | null {
  if (!snapshot.translationEnabled) return error !== null && isDeviceError(error) ? error : null;
  const { assembly, outbound, inbound } = snapshot;
  const failing = [assembly.voice && outbound.lastError, assembly.listen && inbound.lastError];
  return failing.find((code) => code && isDeviceError(code)) || null;
}

/**
 * What the bubble has to signal besides the state of the connection, the
 * worst first. `error`: the error to show now; `peopleShown`: the bubble has
 * the "One voice per person" button, which tells by itself when it gave up.
 */
export function bubbleNotice(
  snapshot: Snapshot,
  view: ModeView,
  error: ErrorCode | null,
  peopleShown: boolean,
): BubbleNotice | null {
  const device = deviceError(snapshot, error);
  if (device) return { kind: "error", code: device };
  if (error !== null && !isDeviceError(error)) {
    // Stopped by itself, or sent to the main window: that is what to say.
    if (HANDLED_APART.includes(error)) return null;
    if (!modeShowsError(view, error)) return { kind: "error", code: error };
  }
  const notes = view.kind === "off" || view.kind === "live" ? view.notes : [];
  if (notes.includes("listenWaitsForApp")) return { kind: "note", note: "listenWaitsForApp" };
  // Windows too old: nothing to do about it, said before starting only.
  if (view.kind === "off" && notes[0]) return { kind: "note", note: notes[0] };
  const { fallback } = snapshot.people;
  if (snapshot.translationEnabled && fallback !== null && !peopleShown) {
    return { kind: "oneVoice", reason: fallback };
  }
  return null;
}
