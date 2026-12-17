import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { languageNameInSentence } from "../../lib/languages";
import { formatTimer, splitDuration } from "../../lib/duration";
import "../live-status/live-status.css";
import { BubbleWave } from "./BubbleWave";
import type { BlockedReason, BubbleView } from "./bubbleView";

/** Short state of a bubble that cannot start from here. */
const BLOCKED_TEXT: Record<BlockedReason | "impossible", string> = {
  languages: "call.notReady",
  app: "bubble.needsApp",
  unsupported: "call.unavailable",
  recording: "recording.title",
  impossible: "call.unavailable",
};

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

  const warning = (v: Extract<BubbleView, { kind: "weak" | "untranslated" }>) => {
    if (v.kind === "weak") {
      return [t(`call.weak.${v.cause}.short`), t(`call.weak.${v.cause}.detail`)];
    }
    const language = languageNameInSentence(v.way.language, i18n.language);
    return [
      t("untranslated.short"),
      t(`untranslated.${v.way.direction}`, { language }),
    ];
  };

  if (view.kind === "live") {
    return (
      <span className="etat-b" data-tauri-drag-region>
        <i className="dot" role="img" aria-label={t("call.live")} data-tauri-drag-region />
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
          {t("call.reconnecting")}
        </span>
      </span>
    );
  }

  if (view.kind === "weak" || view.kind === "untranslated") {
    const [text, detail] = warning(view);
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
    const text = t(BLOCKED_TEXT[view.reason]);
    // The cause and what to do, in one sentence each: read out, and shown
    // on hover (the bubble has no room for them).
    const detail =
      view.reason === "impossible"
        ? t("bubble.impossibleDetail", {
            cause: t(`causes.${view.cause}.cause`),
            hint: t(`causes.${view.cause}.hint`),
          })
        : view.reason === "unsupported"
          ? t("start.unsupported")
          : view.reason === "recording"
            ? t("bubble.recordingWaits")
            : undefined;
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
    const detail = t("bubble.idleStoppedDetail");
    return (
      <span className="etat-b" title={detail} data-tauri-drag-region>
        <span className="pret arret" role="status" data-tauri-drag-region>
          <i className="pt" aria-hidden="true" />
          <span className="arret-t" data-tauri-drag-region>
            {t("bubble.idleStopped")}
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
        {t("call.ready")}
      </span>
    </span>
  );
}
