import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { formatTimer, splitDuration } from "../../lib/duration";
import "../live-status/live-status.css";
import { BubbleWave } from "./BubbleWave";
import { bubbleStatusText } from "./bubbleStatusText";
import type { BubbleView } from "./bubbleView";

interface BubbleStatusProps {
  view: BubbleView;
  elapsedMs: number;
  /** The engine stopped by itself after a long silence. */
  idleStopped: boolean;
}

/**
 * The state block: fixed width, so the bubble does not jump between
 * states. While translating: only the red dot, the timer and the wave.
 */
export function BubbleStatus({ view, elapsedMs, idleStopped }: BubbleStatusProps) {
  const { t, i18n } = useTranslation();

  const { text, detail } = bubbleStatusText(view, idleStopped, t, i18n.language);

  if (view.kind === "live") {
    return (
      <span className="etat-b" data-tauri-drag-region>
        <i className="dot" role="img" aria-label={text} data-tauri-drag-region />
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

  if (view.kind === "connecting") {
    return (
      <span className="etat-b" data-tauri-drag-region>
        <span className="attente" role="status" data-tauri-drag-region>
          <i className="spin" aria-hidden="true" />
          {text}
        </span>
      </span>
    );
  }

  if (view.kind === "weak" || view.kind === "untranslated") {
    return (
      <span className="etat-b" data-tauri-drag-region>
        <i className="dot ambre" aria-hidden="true" data-tauri-drag-region />
        <span className="faible-b" role="status" title={detail} data-tauri-drag-region>
          <Icon name="warn" />
          <span className="etat-t">{text}</span>
        </span>
      </span>
    );
  }

  if (view.kind === "blocked") {
    const impossible = view.reason === "impossible";
    // The detail is read out, and shown on hover (the bubble has no room for it).
    return (
      <span className="etat-b" data-tauri-drag-region>
        <span
          className={impossible ? "erreur-b" : "faible-b"}
          role={impossible ? "alert" : "status"}
          title={detail}
          data-tauri-drag-region
        >
          <Icon name={impossible ? "err" : "warn"} />
          <span className="etat-t">{text}</span>
          {detail && <span className="sr-only-text">{detail}</span>}
        </span>
      </span>
    );
  }

  if (idleStopped) {
    return (
      <span className="etat-b" title={detail} data-tauri-drag-region>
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
    <span className="etat-b" data-tauri-drag-region>
      <span className="pret" role="status" data-tauri-drag-region>
        <i className="pt" aria-hidden="true" />
        {text}
      </span>
    </span>
  );
}
