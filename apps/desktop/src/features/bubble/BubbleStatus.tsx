import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Snapshot } from "../../ipc/types";
import { formatTimer, splitDuration } from "../../lib/duration";
import "../live-status/live-status.css";
import { BubbleWave } from "./BubbleWave";
import { type BubbleView, isFailure } from "./bubbleView";
import { useStatusHover } from "./useStatusHover";

interface BubbleStatusProps {
  snapshot: Snapshot;
  view: BubbleView;
  /** The engine stopped by itself after a long silence. */
  idleStopped: boolean;
}

/**
 * The state block: fixed width, so the bubble does not jump between
 * states. While translating: only the red dot, the timer and the wave; a
 * warning takes the place of the dot, as it may last the whole call.
 */
export function BubbleStatus({ snapshot, view, idleStopped }: BubbleStatusProps) {
  const { t } = useTranslation();
  const { text, detail, words, hover } = useStatusHover(snapshot, view, idleStopped);
  const elapsedMs = snapshot.translationElapsedMs;

  const warned = view.kind === "notice" && !view.severe && snapshot.translationEnabled;
  if (view.kind === "live" || warned) {
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        {warned ? (
          <span className="faible-b" role="status" data-tauri-drag-region>
            <Icon name="warn" />
            <span className="sr-only-text">{words}</span>
          </span>
        ) : (
          <i className="dot" role="img" aria-label={text} data-tauri-drag-region />
        )}
        <span
          className="chrono num"
          role="timer"
          aria-label={t("call.elapsed", splitDuration(elapsedMs))}
          data-tauri-drag-region
        >
          {formatTimer(elapsedMs)}
        </span>
        <BubbleWave />
      </span>
    );
  }

  if (view.kind === "paused") {
    // The detail is read out, and shown on hover.
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        <span className="pret en-pause" role="status" data-tauri-drag-region>
          <Icon name="pause" />
          {text}
          {detail && <span className="sr-only-text">{detail}</span>}
        </span>
      </span>
    );
  }

  if (view.kind === "connecting") {
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        <span className="attente" role="status" data-tauri-drag-region>
          <i className="spin" aria-hidden="true" />
          {text}
        </span>
      </span>
    );
  }

  if (view.kind === "weak" || view.kind === "untranslated") {
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        <i className="dot ambre" aria-hidden="true" data-tauri-drag-region />
        <span className="faible-b" role="status" data-tauri-drag-region>
          <Icon name="warn" />
          <span className="etat-t">{text}</span>
          {detail && <span className="sr-only-text">{detail}</span>}
        </span>
      </span>
    );
  }

  if (view.kind === "blocked" || view.kind === "notice") {
    const failure = isFailure(view);
    // The detail is read out, and shown on hover (the bubble has no room for it).
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        <span
          className={failure ? "erreur-b" : "faible-b"}
          role={failure ? "alert" : "status"}
          data-tauri-drag-region
        >
          <Icon name={failure ? "err" : "warn"} />
          <span className="etat-t">{text}</span>
          {detail && <span className="sr-only-text">{detail}</span>}
        </span>
      </span>
    );
  }

  if (idleStopped) {
    return (
      <span className="etat-b" data-tauri-drag-region {...hover}>
        <span className="pret arret" role="status" data-tauri-drag-region>
          <i className="pt" aria-hidden="true" />
          <span className="arret-t" data-tauri-drag-region>
            {text}
          </span>
          <span className="sr-only-text">{detail}</span>
        </span>
      </span>
    );
  }

  return (
    <span className="etat-b" data-tauri-drag-region {...hover}>
      <span className="pret" role="status" data-tauri-drag-region>
        <i className="pt" aria-hidden="true" />
        {text}
      </span>
    </span>
  );
}
