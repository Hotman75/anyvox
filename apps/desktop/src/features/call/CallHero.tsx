import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { DirectionSnapshot } from "../../ipc/types";
import type { CallView } from "../../lib/callView";
import { formatSeconds } from "../../lib/duration";
import { LiveChips } from "../live-status/LiveChips";
import { LiveTimer } from "../live-status/LiveTimer";
import { PowerButton } from "../power/PowerButton";

interface CallHeroProps {
  view: CallView;
  outbound: DirectionSnapshot;
  elapsedMs: number;
  sameLanguage: boolean;
  onToggle: () => void;
  /** Opens the audio settings (outbound direction switched off). */
  onOpenAudio: () => void;
}

/** The round button and what surrounds it, for each view. */
export function CallHero({
  view,
  outbound,
  elapsedMs,
  sameLanguage,
  onToggle,
  onOpenAudio,
}: CallHeroProps) {
  const { t, i18n } = useTranslation();

  if (view.kind === "live") {
    const latency = outbound.medianLatencyMs ?? outbound.lastLatencyMs;
    // `announce`: connection news is read out; the delay, which changes
    // often, is not.
    let line: { text: string; warn: boolean; announce: boolean } | null = null;
    if (view.retry) line = { text: t(`call.retry.${view.retry}`), warn: true, announce: true };
    else if (view.connection === "weak") line = { text: t("call.mayLag"), warn: true, announce: true };
    else if (view.connection === "connecting")
      line = { text: t("call.connecting"), warn: false, announce: true };
    else if (latency !== null)
      line = {
        text: t("call.delay", { seconds: formatSeconds(latency, i18n.language) }),
        warn: false,
        announce: false,
      };
    return (
      <div className="hero">
        <LiveChips connection={view.connection} />
        <PowerButton on onToggle={onToggle} />
        <LiveTimer elapsedMs={elapsedMs} />
        <div className="go-s">{t("call.pressToStop")}</div>
        {line && (
          <div
            className={line.warn ? "retard" : "retard calme"}
            role={line.announce ? "status" : undefined}
          >
            {line.warn && <Icon name="warn" />}
            {line.text}
          </div>
        )}
      </div>
    );
  }

  if (view.kind === "impossible") {
    return (
      <>
        <div className="hero">
          <PowerButton small on={view.on} onToggle={onToggle} disabled={!view.on} />
          <div className="go-l">{t(view.on ? "call.stop" : "call.start")}</div>
        </div>
        <div className="status">
          <i className="pt err" />
          {t("call.unavailable")}
        </div>
      </>
    );
  }

  if (view.kind === "outboundOff") {
    return (
      <>
        <div className="hero">
          <PowerButton small on onToggle={onToggle} />
          <div className="go-l">{t("call.stop")}</div>
          <div className="go-s">{t("call.outboundOffHint")}</div>
          <button type="button" className="btn sec hero-lien" onClick={onOpenAudio}>
            {t("call.outboundOffAction")}
          </button>
        </div>
        <div className="status" role="status">
          <i className="pt warn" />
          {t("call.outboundOff")}
        </div>
      </>
    );
  }

  const ready = view.kind === "off";
  return (
    <>
      <div className="hero">
        <PowerButton on={false} onToggle={onToggle} disabled={!ready} />
        <div className="go-l">{t("call.start")}</div>
        <div className="go-s">
          {t(!ready ? "call.chooseLanguages" : sameLanguage ? "call.readySame" : "call.readyHint")}
        </div>
      </div>
      <div className="status">
        <i className={ready ? "pt" : "pt warn"} />
        {t(ready ? "call.ready" : "call.notReady")}
      </div>
    </>
  );
}
