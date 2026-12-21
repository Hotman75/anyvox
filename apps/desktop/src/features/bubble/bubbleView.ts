import { type ImpossibleCause, isWeak, type WeakCause } from "../../lib/connection";
import type { ModeView } from "../../lib/modeView";
import type { UntranslatedWay } from "../../lib/untranslated";
import { type BubbleNotice, isSevere, isUrgent } from "./bubbleNotice";

/** Why the bubble cannot start from here: the main window shows what to do. */
export type BlockedReason = "languages" | "app" | "unsupported" | "recording";

/**
 * What the bubble shows, derived from the main window's view. The bubble
 * has no room for the cause card: when translation cannot run, it says
 * "Unavailable", tells the cause and what to do on hover, and its button
 * opens the main window, which shows the card.
 */
export type BubbleView =
  /** Ready to start. */
  | { kind: "off" }
  /** Cannot start from here: languages or app missing, Windows too old, recording to save. */
  | { kind: "blocked"; reason: BlockedReason }
  /** Translation impossible (Internet, key, limit…), for `cause`. */
  | { kind: "blocked"; reason: "impossible"; cause: ImpossibleCause }
  /** Translating: red dot and timer. */
  | { kind: "live" }
  /** Translation on but paused: nothing sent until it resumes. */
  | { kind: "paused" }
  /** Translation on, waiting for a session. */
  | { kind: "connecting" }
  /** Translation on but going badly, for `cause`. */
  | { kind: "weak"; cause: WeakCause }
  /** Translating, but the speech seems to be in the target language already. */
  | { kind: "untranslated"; way: UntranslatedWay }
  /** Something to know, translating or not; `severe`: no sound heard or sent. */
  | { kind: "notice"; notice: BubbleNotice; severe: boolean };

/**
 * `recordingReady`: a "speak" recording waits to be saved; starting again
 * would ask to delete it, which the main window does.
 * `untranslated`: speech that comes back untranslated, if any.
 * `notice`: what else to signal, if anything.
 * `paused`: translation is paused; only a severe notice tells more.
 */
export function bubbleView(
  view: ModeView,
  recordingReady = false,
  untranslated: UntranslatedWay | null = null,
  notice: BubbleNotice | null = null,
  paused = false,
): BubbleView {
  const severe = notice !== null && isSevere(notice);
  switch (view.kind) {
    case "off":
      if (recordingReady) return { kind: "blocked", reason: "recording" };
      return notice ? { kind: "notice", notice, severe } : { kind: "off" };
    case "needsLanguages":
      return { kind: "blocked", reason: "languages" };
    case "needsApp":
      return { kind: "blocked", reason: "app" };
    case "unsupported":
      return { kind: "blocked", reason: "unsupported" };
    case "impossible":
      return { kind: "blocked", reason: "impossible", cause: view.cause };
    case "live":
      if (paused) return notice && severe ? { kind: "notice", notice, severe } : { kind: "paused" };
      if (notice && (severe || (isUrgent(notice) && view.connection !== "connecting"))) {
        return { kind: "notice", notice, severe };
      }
      if (view.connection === "ok") {
        if (untranslated) return { kind: "untranslated", way: untranslated };
        return notice ? { kind: "notice", notice, severe } : { kind: "live" };
      }
      return isWeak(view.connection)
        ? { kind: "weak", cause: view.connection }
        : { kind: "connecting" };
  }
}

/** Tint of the bubble for `view` (class names of bubble.css). */
export function bubbleTone(view: BubbleView): "" | "actif" | "faible" | "erreur" {
  if (view.kind === "live" || view.kind === "connecting") return "actif";
  if (view.kind === "notice") return view.severe ? "erreur" : "faible";
  if (view.kind === "weak" || view.kind === "untranslated") return "faible";
  if (view.kind === "blocked" && view.reason === "impossible") return "erreur";
  return "";
}

/** Whether `view` tells a failure, to be read out at once, not a warning. */
export function isFailure(view: BubbleView): boolean {
  return bubbleTone(view) === "erreur";
}
