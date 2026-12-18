import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Snapshot } from "../../ipc/types";
import { bubbleStatusText } from "./bubbleStatusText";
import type { BubbleView } from "./bubbleView";
import { liveSummary } from "./liveSummary";

/**
 * Words of the state, and its hover, the same in both looks of the bubble:
 * the state with its cause and what to do, then the time, cost and delay
 * while translating normally.
 */
export function useStatusHover(snapshot: Snapshot, view: BubbleView, idleStopped: boolean) {
  const { t, i18n } = useTranslation();
  // Taken as the pointer comes in: a hover that changed every second would
  // blink.
  const [summary, setSummary] = useState<string | null>(null);
  const { text, detail } = bubbleStatusText(view, idleStopped, t, i18n.language);
  const live = view.kind === "live" || (view.kind === "notice" && snapshot.translationEnabled);
  const words = detail ? `${text} · ${detail}` : text;
  return {
    text,
    detail,
    words,
    hover: {
      title: live && summary ? (view.kind === "live" ? summary : `${words}\n${summary}`) : words,
      onPointerEnter: () => setSummary(live ? liveSummary(snapshot, t, i18n.language) : null),
    },
  };
}
