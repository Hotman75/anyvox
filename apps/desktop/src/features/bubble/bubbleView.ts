import type { CallView } from "../../lib/callView";

/**
 * What the bubble shows, derived from the main window's view. The bubble
 * has no room for causes: when translation cannot run, its button opens
 * the main window, which tells why.
 */
export type BubbleView =
  /** Ready to start. */
  | { kind: "off" }
  /** Cannot start from here (languages missing, key, limit…). */
  | { kind: "blocked"; reason: "languages" | "impossible" }
  /** Translating: red dot and timer. */
  | { kind: "live" }
  /** Translation on, waiting for a session. */
  | { kind: "connecting" }
  /** Translation on, original voice played while waiting. */
  | { kind: "weak" }
  /** Translation on but the outbound direction is switched off. */
  | { kind: "outboundOff" };

export function bubbleView(view: CallView): BubbleView {
  switch (view.kind) {
    case "off":
      return { kind: "off" };
    case "needsLanguages":
      return { kind: "blocked", reason: "languages" };
    case "impossible":
      return { kind: "blocked", reason: "impossible" };
    case "outboundOff":
      return { kind: "outboundOff" };
    case "live":
      if (view.connection === "ok") return { kind: "live" };
      return view.connection === "weak" ? { kind: "weak" } : { kind: "connecting" };
  }
}

/** Tint of the bubble for `view` (class names of bubble.css). */
export function bubbleTone(view: BubbleView): "" | "actif" | "faible" | "erreur" {
  if (view.kind === "live" || view.kind === "connecting") return "actif";
  if (view.kind === "weak" || view.kind === "outboundOff") return "faible";
  if (view.kind === "blocked" && view.reason === "impossible") return "erreur";
  return "";
}
