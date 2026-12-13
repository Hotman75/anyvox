import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { App } from "../../ipc/types";
import { LiveLock } from "../lock/LiveLock";
import type { AppLineState } from "./appState";
import "./apps.css";

interface AppLineProps {
  /** Role of the application: "Call app", "Listened app"… */
  label: string;
  state: AppLineState;
  /** The chosen application when it is known (playing sound). */
  app?: App;
  /** Opens the choice of another application. */
  onChange: () => void;
  /** Turns "Change" off. */
  disabled?: boolean;
  /** Why it is off, shown under the line. */
  disabledReason?: string;
  /** Translating: the application cannot change until it stops. */
  locked?: boolean;
}

const STATE_TEXT: Record<AppLineState, string> = {
  none: "apps.none",
  playing: "apps.playing",
  muted: "apps.muted",
  absent: "apps.absent",
};

/**
 * Compact line of a chosen application (call app or listened app): its
 * name, its state and "Change". Greyed out with its reason, or locked while
 * translating.
 */
export function AppLine({
  label,
  state,
  app,
  onChange,
  disabled = false,
  disabledReason,
  locked = false,
}: AppLineProps) {
  const { t } = useTranslation();
  const noteId = useId();
  const off = disabled || locked;
  const name = state === "none" ? t("apps.noneName") : (app?.displayName ?? t("apps.chosen"));
  const reason = locked ? null : disabled ? disabledReason : null;
  return (
    <div className="appline-w">
      <div className={off ? "appline off" : "appline"}>
        <span className={app?.isBrowser ? "ico web" : "ico"} aria-hidden="true">
          <Icon name={app?.isBrowser ? "globe" : "speaker"} />
        </span>
        <span className="tx">
          <small className="cap">{label}</small>
          <b>{name}</b>
          <small className={state === "absent" ? "st warn" : "st"}>{t(STATE_TEXT[state])}</small>
        </span>
        <button
          type="button"
          className="btn sec"
          disabled={off}
          aria-label={t("apps.changeAria", { label })}
          aria-describedby={locked || reason ? noteId : undefined}
          onClick={onChange}
        >
          {t("apps.change")}
        </button>
      </div>
      {locked && <LiveLock id={noteId} className="appline-n" />}
      {reason && (
        <small id={noteId} className="appline-n">
          {reason}
        </small>
      )}
    </div>
  );
}
