import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { selectCallApp } from "../../ipc/devices";
import { discardRecording } from "../../ipc/recording";
import { setCallScope, setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { selectListenApp } from "../../ipc/listen";
import { dismissUsageReset, setLanguages, setVoicePerPerson } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { currentError } from "../../lib/currentError";
import { isDeviceError } from "../../lib/deviceErrors";
import { hearsOthers } from "../../lib/hearsOthers";
import { laneInputOf } from "../../lib/laneView";
import { canStartWithoutApp, launchAppRole, savedApp } from "../../lib/launchApp";
import { modeShowsError, modeView } from "../../lib/modeView";
import { untranslatedView } from "../../lib/untranslated";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { AppPicker } from "../apps/AppPicker";
import type { CauseAction } from "../call-error/causes";
import { outputView } from "../devices/outputView";
import { DirectionSentence } from "../languages/DirectionSentence";
import { useContentHeight } from "../main-height/useContentHeight";
import { LanguagePicker } from "../languages/LanguagePicker";
import { MODE_PANEL_ID, ModeTabs } from "../mode-tabs/ModeTabs";
import { useModeTabs } from "../mode-tabs/useModeTabs";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { ScopeSelector } from "../scope/ScopeSelector";
import { RecordingArea } from "../speak/RecordingArea";
import { StartBlock, type StartMode } from "../start/StartBlock";
import { TitleBar } from "../title-bar/TitleBar";
import { UpdateNote } from "../updates/UpdateNote";
import { CableMissingNote } from "./CableMissingNote";
import { CapUsageNote } from "./CapUsageNote";
import { FallbackNote } from "./FallbackNote";
import { ModeLanes } from "./ModeLanes";
import { OutputLine } from "./OutputLine";
import { PeopleSwitch } from "./PeopleSwitch";
import { StartOverConfirm } from "./StartOverConfirm";
import { UntranslatedNote } from "./UntranslatedNote";
import "./mode-window.css";

/** Delay shown under the start bar: the voice's, or the listening's alone. */
function delayOf(snapshot: Snapshot): number | null {
  const d = snapshot.assembly.voice ? snapshot.outbound : snapshot.inbound;
  return d.medianLatencyMs ?? d.lastLatencyMs;
}

/** Hint of the start bar for the current mode. */
function startMode(snapshot: Snapshot): StartMode {
  if (snapshot.mode === "listen") return "listen";
  if (snapshot.mode === "speak") {
    return snapshot.settings.speakOutput.kind === "file" ? "speakFile" : "speak";
  }
  const scope = snapshot.settings.callScope;
  return scope === "both" ? "call" : scope === "mine" ? "callMine" : "callOther";
}

/**
 * Main window of every mode, kept light: the tabs, the languages, who a
 * call translates, where "listen" and "speak" play, a voice for each person
 * heard, the recording of "speak", the start button and, under it so that
 * it never moves, what goes wrong. The window takes the height of it all.
 * Devices and volumes live in Settings > Audio; the application to translate
 * is asked when Start is pressed (`AppPicker`).
 */
export function ModeWindow({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const lastError = useEngine(currentError);
  const setError = useEngine((s) => s.setError);
  const untranslatedDismissed = useEngine((s) => s.untranslatedDismissed);
  const dismissUntranslated = useEngine((s) => s.dismissUntranslated);
  const openSettings = useSettingsPage((s) => s.open);
  const [openTheirs, setOpenTheirs] = useState(0);
  const [startOver, setStartOver] = useState(false);
  const [pickingApp, setPickingApp] = useState(false);
  const report = (e: unknown) => setError(errorCode(e));
  const tabs = useModeTabs(snapshot);
  // Another tab looked at while this mode translates: settings only.
  const busyIn = tabs.busyIn;

  const { assembly, settings, devices } = snapshot;
  const trying = snapshot.mode === "tryVoice";
  const body = useRef<HTMLElement>(null);
  useContentHeight(body, MODE_PANEL_ID, trying);
  const view = modeView(assembly, laneInputOf(snapshot));
  const live = view.kind === "live";
  const connected = view.kind === "live" && view.connection === "ok";
  const pair = settings.languages;
  const sameLanguage = pair !== null && pair.mine === pair.theirs;
  // Translating, but the voice seems to be in the target language already.
  const untranslated =
    connected && busyIn === null && !untranslatedDismissed ? untranslatedView(snapshot) : null;
  // Only a recording to a file holds the next start back (`recording_pending`).
  const recordingReady =
    snapshot.mode === "speak" &&
    settings.speakOutput.kind === "file" &&
    snapshot.recording.state === "ready";

  // The mode translates an application: Start asks which one first.
  const appRole = launchAppRole(snapshot);
  // The voice goes to the virtual cable, which is missing.
  const cableMissing =
    busyIn === null &&
    assembly.voice?.output.kind === "cable" && devices.virtualMic.status !== "ready";

  // Started elsewhere (the bubble) or no application to ask for any more:
  // the question is dropped, not shown again later.
  useEffect(() => {
    if (snapshot.translationEnabled || !appRole) setPickingApp(false);
  }, [snapshot.translationEnabled, appRole]);

  const begin = () => {
    if (appRole) setPickingApp(true);
    else setTranslationEnabled(true).catch(report);
  };
  const toggle = () => {
    if (snapshot.translationEnabled) setTranslationEnabled(false).catch(report);
    // The engine refuses to start over a recording not saved yet: ask
    // first, then delete it explicitly.
    else if (recordingReady) setStartOver(true);
    else begin();
  };
  const dropAndStart = () => {
    setStartOver(false);
    discardRecording()
      .then(() => {
        if (appRole) setPickingApp(true);
        else return setTranslationEnabled(true);
      })
      .catch(report);
  };
  const launch = (id: string) => {
    setPickingApp(false);
    const select = appRole === "listen" ? selectListenApp : selectCallApp;
    select(id)
      .then(() => setTranslationEnabled(true))
      .catch(report);
  };

  // My voice alone: no call app, the other person's voice waits for one.
  const launchWithout = () => {
    setPickingApp(false);
    const cleared = settings.callApp === null ? Promise.resolve() : selectCallApp(null);
    cleared.then(() => setTranslationEnabled(true)).catch(report);
  };

  const act = (action: CauseAction) => {
    if (action.kind === "languages") setOpenTheirs((n) => n + 1);
    else if (action.kind === "retry") {
      // Off then on: a new connection at once, without waiting for the next try.
      setTranslationEnabled(false)
        .then(() => setTranslationEnabled(true))
        .catch(report);
    } else openSettings(action.section);
  };
  // Asked for again while on: tried again at once, the translation going on.
  const retryPeople = () => void setVoicePerPerson(true).catch(report);
  const openAudio = () => act({ kind: "settings", section: "audio" });

  const classes = ["win", "mode", live ? "direct" : "", view.kind === "impossible" ? "impossible" : ""]
    .filter(Boolean)
    .join(" ");

  if (trying) {
    return (
      <div className={classes}>
        <TitleBar variant="main" />
        <main ref={body} className="body mode-body" aria-label={t("tryVoice.inProgress")}>
          <ModeTabs value={tabs.shown} onChange={tabs.pick} />
          <div
            id={MODE_PANEL_ID}
            className="mode-panel"
            role="tabpanel"
            aria-label={t(`modes.${tabs.shown}`)}
          >
            <Note>
              <p>{t("tryVoice.inProgress")}</p>
            </Note>
            <UpdateNote snapshot={snapshot} onError={report} />
          </div>
        </main>
      </div>
    );
  }

  return (
    <div className={classes}>
      <TitleBar variant="main" />
      <main ref={body} className="body mode-body" aria-label={t(`modes.${tabs.shown}`)}>
        <ModeTabs value={tabs.shown} onChange={tabs.pick} />
        <div
          id={MODE_PANEL_ID}
          className="mode-panel"
          role="tabpanel"
          aria-label={t(`modes.${tabs.shown}`)}
        >
          <LanguagePicker
            pair={pair}
            recent={settings.recentLanguages}
            favorites={settings.favoriteLanguages}
            openTheirs={openTheirs}
            confirmChanges={snapshot.translationEnabled}
            roles={tabs.shown === "call" ? "pair" : tabs.shown}
          />
          <div className="mode-cfg">
            {tabs.shown !== "call" && <DirectionSentence pair={pair} roles={tabs.shown} />}
            {tabs.shown !== "call" && (
              <OutputLine output={outputView(snapshot, tabs.shown)} onOpen={openAudio} />
            )}
            {tabs.shown === "speak" && (
              <RecordingArea recording={snapshot.recording} onError={report} />
            )}
            {tabs.shown === "call" && (
              <ScopeSelector
                value={settings.callScope}
                appCapture={devices.appCaptureSupported}
                compact={snapshot.translationEnabled}
                onChange={(scope) => setCallScope(scope).catch(report)}
              />
            )}
            {hearsOthers(snapshot, tabs.shown) && (
              <PeopleSwitch snapshot={snapshot} onSetUp={openAudio} onError={report} />
            )}
          </div>
          <div className="mode-act">
            {live && busyIn === null && (
              <ModeLanes
                pair={pair}
                voice={assembly.voice !== null}
                listen={assembly.listen?.app != null}
                output={snapshot.outbound.output}
              />
            )}
            <StartBlock
              mode={startMode(snapshot)}
              view={view}
              elapsedMs={snapshot.translationElapsedMs}
              delayMs={delayOf(snapshot)}
              sameLanguage={sameLanguage}
              attention={cableMissing || (lastError !== null && isDeviceError(lastError))}
              disabled={snapshot.recording.saving || tabs.syncing}
              on={snapshot.translationEnabled}
              onToggle={toggle}
              onAction={act}
              busyIn={busyIn}
            />
          </div>
          <div className="mode-alerts">
            {sameLanguage && !live && <SameLanguageNote />}
            {untranslated && (
              <UntranslatedNote
                view={untranslated}
                onSwap={(next) => setLanguages(next).catch(report)}
                onDismiss={dismissUntranslated}
              />
            )}
            {busyIn === null && <FallbackNote state={snapshot.people} onRetry={retryPeople} />}
            {cableMissing && <CableMissingNote onSetUp={openAudio} />}
            <CapUsageNote
              snapshot={snapshot}
              onDismissReset={() => dismissUsageReset().catch(report)}
            />
            {lastError && !modeShowsError(view, lastError) && (
              <Note tone="err" role="alert" onDismiss={() => setError(null)}>
                <p>{t(`errors.${lastError}`, { defaultValue: t("errors.unknown") })}</p>
              </Note>
            )}
            <UpdateNote snapshot={snapshot} onError={report} />
          </div>
        </div>
      </main>
      {startOver && (
        <StartOverConfirm onConfirm={dropAndStart} onCancel={() => setStartOver(false)} />
      )}
      {/* Gone once the mode needs no application or translation is on
          (started from the bubble meanwhile). */}
      {pickingApp && appRole && !snapshot.translationEnabled && (
        <AppPicker
          title={t("apps.pick")}
          apps={devices.apps}
          value={savedApp(snapshot, appRole)}
          emptyText={t(appRole === "call" ? "audio.callAppEmpty" : "listen.empty")}
          onLaunch={launch}
          onLaunchWithout={canStartWithoutApp(snapshot, appRole) ? launchWithout : undefined}
          onCancel={() => setPickingApp(false)}
        />
      )}
    </div>
  );
}
