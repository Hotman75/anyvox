import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { selectListenApp, setOriginalVolume } from "../../ipc/listen";
import { openSettingsWindow } from "../../ipc/window";
import { causeShowsError } from "../../lib/callView";
import { listenView } from "../../lib/listenView";
import { useEngine } from "../../state/engine";
import type { CauseAction } from "../call-error/causes";
import { CallErrorCard } from "../call-error/CallErrorCard";
import { LanguagePicker } from "../languages/LanguagePicker";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { ListenLane } from "../speak-wave/ListenLane";
import { TitleBar } from "../title-bar/TitleBar";
import { BrowserWarning } from "./BrowserWarning";
import { ListenAppPicker, ListenedApp } from "./ListenAppPicker";
import { ListenStartRow } from "./ListenStartRow";
import { OriginalVolume } from "./OriginalVolume";
import "../call/call.css";
import "./listen.css";

/**
 * Main window, "listen" mode: an application (video, stream, podcast)
 * translated into the headphones, its own sound lowered while the
 * translation plays.
 */
export function ListenWindow() {
  const { t } = useTranslation();
  const snapshot = useEngine((s) => s.snapshot);
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  const [openTheirs, setOpenTheirs] = useState(0);

  if (!snapshot) {
    return (
      <div className="win listen">
        <TitleBar variant="main" />
        <div className="body" aria-busy="true" />
      </div>
    );
  }

  const view = listenView(snapshot);
  const { settings, devices } = snapshot;
  const pair = settings.languages;
  const live = view.kind === "live";
  const on = live || (view.kind === "impossible" && view.on);
  const chosen = devices.apps.find((a) => a.id === settings.listenApp);
  const report = (e: unknown) => setError(errorCode(e));

  const toggle = () => {
    setTranslationEnabled(!snapshot.translationEnabled).catch(report);
  };
  const act = (action: CauseAction) => {
    if (action.kind === "languages") setOpenTheirs((n) => n + 1);
    else if (action.kind === "retry") {
      setTranslationEnabled(false)
        .then(() => setTranslationEnabled(true))
        .catch(report);
    } else openSettingsWindow(action.section).catch(report);
  };
  const shownByCard =
    lastError !== null && view.kind === "impossible" && causeShowsError(view.cause, lastError);

  return (
    <div className={live ? "win call listen direct" : "win call listen"}>
      <TitleBar variant="main" />
      <main className="body" aria-label={t(on ? "listen.inProgress" : "listen.title")}>
        <ModeTabs />
        {view.kind === "unsupported" ? (
          <Note tone="err" className="listen-note">
            <p>{t("listen.unsupported")}</p>
          </Note>
        ) : on ? (
          <ListenedApp app={chosen} />
        ) : (
          <ListenAppPicker
            apps={devices.apps}
            value={settings.listenApp}
            onChange={(id) => selectListenApp(id).catch(report)}
          />
        )}
        <LanguagePicker pair={pair} recent={settings.recentLanguages} openTheirs={openTheirs} />
        <OriginalVolume
          percent={settings.originalVolume}
          onChange={(percent) => setOriginalVolume(percent).catch(report)}
        />
        {!on && chosen?.isBrowser && <BrowserWarning />}
        {view.kind === "impossible" && <CallErrorCard cause={view.cause} onAction={act} />}
        {lastError && !shownByCard && (
          <Note tone="err" role="alert" className="listen-note" onDismiss={() => setError(null)}>
            <p>{t(`errors.${lastError}`, { defaultValue: t("errors.unknown") })}</p>
          </Note>
        )}
        <div className="bas">
          {live && (
            <div className="lanes" role="group" aria-label={t("call.activity")}>
              <ListenLane pair={pair} />
            </div>
          )}
          <ListenStartRow view={view} elapsedMs={snapshot.translationElapsedMs} onToggle={toggle} />
        </div>
      </main>
    </div>
  );
}
