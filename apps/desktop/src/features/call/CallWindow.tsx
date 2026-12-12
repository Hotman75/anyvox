import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { openSettingsWindow } from "../../ipc/window";
import { callView, viewShowsError } from "../../lib/callView";
import { useEngine } from "../../state/engine";
import type { CauseAction } from "../call-error/causes";
import { CallErrorCard } from "../call-error/CallErrorCard";
import { LanguagePicker } from "../languages/LanguagePicker";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { SpeakLane } from "../speak-wave/SpeakLane";
import { TitleBar } from "../title-bar/TitleBar";
import { CallHero } from "./CallHero";
import "./call.css";

/** Main window, Call mode, outbound direction. */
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
    else openSettingsWindow(action.section).catch((e: unknown) => setError(errorCode(e)));
  };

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
          onOpenAudio={() => act({ kind: "settings", section: "audio" })}
        />
        {live && <SpeakLane pair={pair} output={snapshot.outbound.output} />}
      </main>
    </div>
  );
}
