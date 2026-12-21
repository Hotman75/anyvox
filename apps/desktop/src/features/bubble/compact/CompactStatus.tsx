import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../../components/ui/Icon";
import type { Snapshot } from "../../../ipc/types";
import { formatTimer, splitDuration } from "../../../lib/duration";
import { type BubbleView, isFailure } from "../bubbleView";
import { useStatusHover } from "../useStatusHover";
import { CompactWave } from "./CompactWave";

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
    case "paused":
      return [<Icon name="pause" />, "pret"];
    case "weak":
    case "untranslated":
      return [<Icon name="warn" />, "attention"];
    case "notice":
      return view.severe ? [<Icon name="err" />, "echec"] : [<Icon name="warn" />, "attention"];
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
  const { t } = useTranslation();
  const { words, hover } = useStatusHover(snapshot, view, idleStopped);
  const live = view.kind === "live";
  const [shape, colour] = drawing(view, idleStopped);
  return (
    <span className={`ce ${colour}`} data-tauri-drag-region {...hover}>
      {shape}
      <span className="sr-only-text" role={isFailure(view) ? "alert" : "status"}>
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
