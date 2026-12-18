import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../../components/ui/Icon";
import type { Snapshot } from "../../../ipc/types";
import { formatTimer, splitDuration } from "../../../lib/duration";
import { bubbleStatusText } from "../bubbleStatusText";
import type { BubbleView } from "../bubbleView";
import { CompactWave } from "./CompactWave";
import { compactSummary } from "./compactSummary";

interface CompactStatusProps {
  snapshot: Snapshot;
  view: BubbleView;
  /** The engine stopped by itself after a long silence. */
  idleStopped: boolean;
}

/** Drawing of the state, always in the same room, and its colour. */
function drawing(view: BubbleView, idleStopped: boolean): [ReactNode, string] {
  switch (view.kind) {
    case "live":
      return [<CompactWave live />, "actif"];
    case "connecting":
      return [<i className="spin" aria-hidden="true" />, "actif"];
    case "weak":
    case "untranslated":
      return [<Icon name="warn" />, "attention"];
    case "blocked":
      return view.reason === "impossible"
        ? [<Icon name="err" />, "echec"]
        : [<Icon name="warn" />, "attention"];
    case "off":
      return idleStopped
        ? [<Icon name="moon" />, "attention"]
        : [<CompactWave live={false} />, "pret"];
  }
}

/**
 * The state as a drawing; its words are read out, and shown on hover with
 * the cause and what to do. The bubble moves by it.
 */
export function CompactStatus({ snapshot, view, idleStopped }: CompactStatusProps) {
  const { t, i18n } = useTranslation();
  // Taken as the pointer comes in: a hover that changed every second would
  // blink.
  const [summary, setSummary] = useState<string | null>(null);
  const { text, detail } = bubbleStatusText(view, idleStopped, t, i18n.language);
  const live = view.kind === "live";
  const words = detail ? `${text} · ${detail}` : text;
  const [shape, colour] = drawing(view, idleStopped);
  return (
    <span
      className={`ce ${colour}`}
      title={(live && summary) || words}
      onPointerEnter={() =>
        setSummary(live ? compactSummary(snapshot, t, i18n.language) : null)
      }
      data-tauri-drag-region
    >
      {shape}
      <span
        className="sr-only-text"
        role={view.kind === "blocked" && view.reason === "impossible" ? "alert" : "status"}
      >
        {words}
      </span>
      {live && (
        <span
          className="sr-only-text"
          role="timer"
          aria-label={t("call.elapsed", splitDuration(snapshot.translationElapsedMs))}
        >
          {formatTimer(snapshot.translationElapsedMs)}
        </span>
      )}
    </span>
  );
}
