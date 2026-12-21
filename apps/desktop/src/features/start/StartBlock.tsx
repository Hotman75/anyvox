import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { isWeak } from "../../lib/connection";
import { formatSeconds } from "../../lib/duration";
import type { ModeView } from "../../lib/modeView";
import { CallErrorCard } from "../call-error/CallErrorCard";
import type { CauseAction } from "../call-error/causes";
import { LiveChips } from "../live-status/LiveChips";
import { LiveTimer } from "../live-status/LiveTimer";
import { PauseButton } from "../pause/PauseButton";
import { PowerButton } from "../power/PowerButton";
import "./start.css";

/** Which hint a mode shows next to "Start". */
export type StartMode = "call" | "callMine" | "callOther" | "listen" | "speak" | "speakFile";

interface StartBlockProps {
  mode: StartMode;
  view: ModeView;
  elapsedMs: number;
  /** Delay of the translation, once measured. */
  delayMs?: number | null;
  /** The two languages are the same (said instead of the hint). */
  sameLanguage?: boolean;
  /** A message below tells what would go wrong: "Ready" would contradict it. */
  attention?: boolean;
  /** Starting is held back for now (a recording is being saved). */
  disabled?: boolean;
  /** Translation on while the mode cannot run (e.g. unsupported): offers to stop. */
  on?: boolean;
  /** Translation is paused (live only): nothing is sent until it resumes. */
  paused?: boolean;
  onToggle: () => void;
  /** Fixes what holds translation back (e.g. opens the key settings). */
  onAction: (action: CauseAction) => void;
  /** Another tab is looked at while this mode translates: Start is greyed. */
  busyIn?: "call" | "listen" | "speak" | null;
}

/**
 * The start area shared by the modes, under their settings: the round
 * button, centred, with what pressing it does and whether it can under it.
 * When translation is impossible (no key…), the button stays in place,
 * greyed, with the reason in red under it. While translating: the connection
 * above the button, a pause button beside it; the timer, how to stop and the
 * delay under it. Paused: "Paused" above, and what it means under it. The
 * settings of the mode stay above it, in view; the notes go under it, so they
 * never move it.
 */
export function StartBlock({
  mode,
  view,
  elapsedMs,
  delayMs = null,
  sameLanguage = false,
  attention = false,
  disabled = false,
  on = false,
  paused = false,
  onToggle,
  onAction,
  busyIn = null,
}: StartBlockProps) {
  const { t, i18n } = useTranslation();

  if (busyIn) {
    return (
      <div className="start-block off">
        <div className="start-main">
          <PowerButton compact on={false} onToggle={onToggle} disabled />
          <div className="start-tx">
            <div className="start-l muted">{t("start.start")}</div>
            <div className="start-s">{t("start.busyIn", { mode: t(`modes.${busyIn}`) })}</div>
          </div>
          <div className="start-status" role="status">
            <i className="pt warn" />
            {t("start.busy")}
          </div>
        </div>
      </div>
    );
  }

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
    // Paused: the connection does not matter until it resumes.
    if (paused) line = { text: t("call.pausedDetail"), warn: false, announce: false };
    else if (view.retry) line = { text: t(`call.retry.${view.retry}`), warn: true, announce: true };
    else if (isWeak(view.connection))
      line = { text: t(`call.weak.${view.connection}.detail`), warn: true, announce: true };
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
        <div className="start-main">
          <LiveChips connection={view.connection} paused={paused} />
          <div className="start-buttons">
            <PowerButton compact on onToggle={onToggle} />
            <PauseButton paused={paused} className="pause-btn" />
          </div>
          <div className="start-tx">
            <LiveTimer elapsedMs={elapsedMs} />
            <div className="start-s">{t("call.pressToStop")}</div>
          </div>
          {line && (
            <div
              className={line.warn ? "start-line warn" : "start-line"}
              role={line.announce ? "status" : undefined}
            >
              {line.warn && <Icon name="warn" />}
              {line.text}
            </div>
          )}
        </div>
        {notes}
      </div>
    );
  }

  if (view.kind === "impossible") {
    return (
      <div className="start-block off impossible">
        <div className="start-main">
          <PowerButton compact on={view.on} onToggle={onToggle} disabled={!view.on} />
          <div className="start-tx">
            <div className="start-l muted">{t(view.on ? "start.stop" : "start.start")}</div>
          </div>
          <CallErrorCard cause={view.cause} onAction={onAction} inline />
        </div>
      </div>
    );
  }

  // An application still to choose does not hold Start back: pressing it
  // asks which one (the main window's AppPicker).
  const ready = view.kind === "off" || view.kind === "needsApp";
  const waiting =
    view.kind === "needsLanguages"
      ? "start.needsLanguages"
      : view.kind === "needsApp"
        ? "start.needsApp"
        : view.kind === "unsupported"
          ? "start.unsupported"
          : null;
  if (on && !ready) {
    // On, though the mode cannot run (e.g. unsupported): only a way to stop.
    return (
      <div className="start-block off">
        <div className="start-main">
          <PowerButton compact on onToggle={onToggle} />
          <div className="start-tx">
            <div className="start-l">{t("start.stop")}</div>
            {waiting && <div className="start-s">{t(waiting)}</div>}
          </div>
          <div className="start-status" role="status">
            <i className="pt warn" />
            {t("start.notReady")}
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="start-block off">
      <div className="start-main">
        <PowerButton compact on={false} onToggle={onToggle} disabled={!ready || disabled} />
        <div className="start-tx">
          <div className="start-l">{t("start.start")}</div>
          <div className="start-s">
            {t(waiting ?? (sameLanguage ? "start.sameLanguage" : `start.hint.${mode}`))}
          </div>
        </div>
        <div className="start-status">
          <i className={ready && !attention ? "pt" : "pt warn"} />
          {t(!ready ? "start.notReady" : attention ? "start.seeBelow" : "start.ready")}
        </div>
      </div>
      {notes}
    </div>
  );
}
