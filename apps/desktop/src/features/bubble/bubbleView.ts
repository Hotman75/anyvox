import { type ImpossibleCause, isWeak, type WeakCause } from "../../lib/connection";
import type { ModeView } from "../../lib/modeView";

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
  /** Translation on, waiting for a session. */
  | { kind: "connecting" }
  /** Translation on but going badly, for `cause`. */
  | { kind: "weak"; cause: WeakCause };

/**
 * `recordingReady`: a "speak" recording waits to be saved; starting again
 * would ask to delete it, which the main window does.
 */
export function bubbleView(view: ModeView, recordingReady = false): BubbleView {
  switch (view.kind) {
    case "off":
      return recordingReady ? { kind: "blocked", reason: "recording" } : { kind: "off" };
    case "needsLanguages":
      return { kind: "blocked", reason: "languages" };
    case "needsApp":
      return { kind: "blocked", reason: "app" };
    case "unsupported":
      return { kind: "blocked", reason: "unsupported" };
    case "impossible":
      return { kind: "blocked", reason: "impossible", cause: view.cause };
    case "live":
      if (view.connection === "ok") return { kind: "live" };
      return isWeak(view.connection)
        ? { kind: "weak", cause: view.connection }
        : { kind: "connecting" };
  }
}

/** Tint of the bubble for `view` (class names of bubble.css). */
export function bubbleTone(view: BubbleView): "" | "actif" | "faible" | "erreur" {
  if (view.kind === "live" || view.kind === "connecting") return "actif";
  if (view.kind === "weak") return "faible";
  if (view.kind === "blocked" && view.reason === "impossible") return "erreur";
  return "";
}
