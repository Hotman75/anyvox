import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { ModeView } from "../../lib/modeView";
import { formatSeconds } from "../../lib/duration";
import { LiveChips } from "../live-status/LiveChips";
import { LiveTimer } from "../live-status/LiveTimer";
import { PowerButton } from "../power/PowerButton";
import "./start.css";

/** Which hint a mode shows under "Start". */
export type StartMode = "call" | "listen" | "speak";

interface StartBlockProps {
  mode: StartMode;
  view: ModeView;
  elapsedMs: number;
  /** Delay of the translation, once measured. */
  delayMs?: number | null;
  /** The two languages are the same (a note under "Start"). */
  sameLanguage?: boolean;
  onToggle: () => void;
}

/**
 * The action block shared by the modes: the big round button centred, the
 * state, the timer while on, and the cause when starting is impossible.
 * Merges what `CallHero` and `ListenStartRow` show.
 */
export function StartBlock({
  mode,
  view,
  elapsedMs,
  delayMs = null,
  sameLanguage = false,
  onToggle,
}: StartBlockProps) {
  const { t, i18n } = useTranslation();

  const notes = (view.kind === "off" || view.kind === "live") && view.notes.length > 0 && (
    <ul className="start-notes">
      {view.notes.map((n) => (
        <li key={n}>
          <Icon name="info" />
          {t(`start.notes.${n}`)}
        </li>
      ))}
    </ul>
  );

  if (view.kind === "live") {
    // `announce`: connection news is read out; the delay, which changes
    // often, is not.
    let line: { text: string; warn: boolean; announce: boolean } | null = null;
    if (view.retry) line = { text: t(`call.retry.${view.retry}`), warn: true, announce: true };
    else if (view.connection === "weak")
      line = { text: t("call.mayLag"), warn: true, announce: true };
    else if (view.connection === "connecting")
      line = { text: t("call.connecting"), warn: false, announce: true };
    else if (delayMs !== null)
      line = {
        text: t("call.delay", { seconds: formatSeconds(delayMs, i18n.language) }),
        warn: false,
        announce: false,
      };
    return (
      <div className="start-block live">
        <LiveChips connection={view.connection} />
        <PowerButton on onToggle={onToggle} />
        <LiveTimer elapsedMs={elapsedMs} />
        <div className="start-s">{t("call.pressToStop")}</div>
        {line && (
          <div
            className={line.warn ? "start-line warn" : "start-line"}
            role={line.announce ? "status" : undefined}
          >
            {line.warn && <Icon name="warn" />}
            {line.text}
          </div>
        )}
        {notes}
      </div>
    );
  }

  if (view.kind === "impossible") {
    return (
      <div className="start-block off">
        <PowerButton small on={view.on} onToggle={onToggle} disabled={!view.on} />
        <div className="start-l muted">{t(view.on ? "start.stop" : "start.start")}</div>
        <div className="start-status" role="status">
          <i className="pt err" />
          {t("start.unavailable")}
        </div>
      </div>
    );
  }

  const ready = view.kind === "off";
  const waiting =
    view.kind === "needsLanguages"
      ? "start.needsLanguages"
      : view.kind === "needsApp"
        ? "start.needsApp"
        : view.kind === "unsupported"
          ? "start.unsupported"
          : null;
  return (
    <div className="start-block off">
      <PowerButton on={false} onToggle={onToggle} disabled={!ready} />
      <div className="start-l">{t("start.start")}</div>
      <div className="start-s">
        {t(waiting ?? (sameLanguage ? "start.sameLanguage" : `start.hint.${mode}`))}
      </div>
      <div className="start-status">
        <i className={ready ? "pt" : "pt warn"} />
        {t(ready ? "start.ready" : "start.notReady")}
      </div>
      {notes}
    </div>
  );
}
