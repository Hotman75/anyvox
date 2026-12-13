import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { openSettingsWindow } from "../../ipc/window";
import { callView, viewShowsError } from "../../lib/callView";
import { inboundIssue, inboundReady } from "../../lib/inbound";
import { useEngine } from "../../state/engine";
import type { CauseAction } from "../call-error/causes";
import { CallErrorCard } from "../call-error/CallErrorCard";
import { InboundNotice } from "../inbound/InboundNotice";
import { LanguagePicker } from "../languages/LanguagePicker";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { ListenLane } from "../speak-wave/ListenLane";
import { SpeakLane } from "../speak-wave/SpeakLane";
import { TitleBar } from "../title-bar/TitleBar";
import { CallHero } from "./CallHero";
import "./call.css";

/** Main window, Call mode: both directions. */
export function CallWindow() {
  const { t } = useTranslation();
  const snapshot = useEngine((s) => s.snapshot);
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  const [openTheirs, setOpenTheirs] = useState(0);

  if (!snapshot) {
    return (
      <div className="win call">
        <TitleBar variant="main" />
        <div className="body" aria-busy="true" />
      </div>
    );
  }

  const view = callView(snapshot);
  const pair = snapshot.settings.languages;
  const sameLanguage = pair !== null && pair.mine === pair.theirs;
  const live = view.kind === "live";

  const toggle = () => {
    setTranslationEnabled(!snapshot.translationEnabled).catch((e: unknown) =>
      setError(errorCode(e)),
    );
  };

  const act = (action: CauseAction) => {
    if (action.kind === "languages") setOpenTheirs((n) => n + 1);
    else if (action.kind === "retry") {
      // Off then on: a new connection at once, without waiting for the next try.
      setTranslationEnabled(false)
        .then(() => setTranslationEnabled(true))
        .catch((e: unknown) => setError(errorCode(e)));
    } else openSettingsWindow(action.section).catch((e: unknown) => setError(errorCode(e)));
  };
  const openAudio = () => act({ kind: "settings", section: "audio" });
  // The card already tells why nothing is translated; no languages, nothing to start.
  const inbound =
    view.kind === "impossible" || view.kind === "needsLanguages" || snapshot.mode !== "call"
      ? null
      : inboundIssue(snapshot);

  const classes = [
    "win",
    "call",
    live ? "direct" : "",
    view.kind === "impossible" ? "impossible" : "",
    view.kind === "outboundOff" ? "coupe" : "",
  ]
    .concat(live && view.connection !== "ok" ? ["faible"] : [])
    .filter(Boolean)
    .join(" ");

  return (
    <div className={classes}>
      <TitleBar variant="main" />
      <main
        className="body"
        aria-label={
          snapshot.mode === "tryVoice"
            ? t("tryVoice.inProgress")
            : t(`states.${snapshot.outbound.state.name}`)
        }
      >
        <ModeTabs />
        <LanguagePicker
          pair={pair}
          recent={snapshot.settings.recentLanguages}
          openTheirs={openTheirs}
        />
        {sameLanguage && !live && <SameLanguageNote />}
        {view.kind === "impossible" && <CallErrorCard cause={view.cause} onAction={act} />}
        {inbound && <InboundNotice issue={inbound} onOpenAudio={openAudio} />}
        {lastError && !viewShowsError(view, lastError) && (
          <Note tone="err" role="alert" className="call-note" onDismiss={() => setError(null)}>
            <p>{t(`errors.${lastError}`, { defaultValue: t("errors.unknown") })}</p>
          </Note>
        )}
        <CallHero
          view={view}
          outbound={snapshot.outbound}
          elapsedMs={snapshot.translationElapsedMs}
          sameLanguage={sameLanguage}
          onToggle={toggle}
          onOpenAudio={openAudio}
        />
        {live && (
          <SpeakLane pair={pair} output={snapshot.outbound.output}>
            {inboundReady(snapshot) && <ListenLane pair={pair} />}
          </SpeakLane>
        )}
      </main>
    </div>
  );
}
