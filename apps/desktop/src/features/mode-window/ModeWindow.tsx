import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { discardRecording } from "../../ipc/recording";
import { setCallScope, setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import type { Snapshot } from "../../ipc/types";
import { openSettingsWindow } from "../../ipc/window";
import { laneInputOf } from "../../lib/laneView";
import { modeShowsError, modeView } from "../../lib/modeView";
import { useEngine } from "../../state/engine";
import type { CauseAction } from "../call-error/causes";
import { CallErrorCard } from "../call-error/CallErrorCard";
import { LanguagePicker } from "../languages/LanguagePicker";
import { ListenPanel } from "../listen/ListenPanel";
import { ModeTabs } from "../mode-tabs/ModeTabs";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { ScopeSelector } from "../scope/ScopeSelector";
import { RecordingArea } from "../speak/RecordingArea";
import { StartBlock, type StartMode } from "../start/StartBlock";
import { TitleBar } from "../title-bar/TitleBar";
import { VoicePanel } from "../voice/VoicePanel";
import { ModeLanes } from "./ModeLanes";
import { StartOverConfirm } from "./StartOverConfirm";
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
  return "call";
}

/**
 * Main window of every mode, composed from the chains the mode runs
 * (`snapshot.assembly`): "My voice" for the voice chain, "The other person"
 * or "What you listen to" for the listening one, and the start bar.
 */
export function ModeWindow({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const lastError = useEngine((s) => s.lastError);
  const setError = useEngine((s) => s.setError);
  const [openTheirs, setOpenTheirs] = useState(0);
  const [startOver, setStartOver] = useState(false);
  const report = (e: unknown) => setError(errorCode(e));

  const { assembly, settings, devices } = snapshot;
  const trying = snapshot.mode === "tryVoice";
  const view = modeView(assembly, laneInputOf(snapshot));
  const live = view.kind === "live";
  // What cannot change while translating stays locked as long as it is on,
  // even when the session waits, retries or cannot run.
  const locked = snapshot.translationEnabled;
  const pair = settings.languages;
  const sameLanguage = pair !== null && pair.mine === pair.theirs;
  // Only a recording to a file holds the next start back (`recording_pending`).
  const recordingReady =
    snapshot.mode === "speak" &&
    settings.speakOutput.kind === "file" &&
    snapshot.recording.state === "ready";

  const start = () => setTranslationEnabled(true).catch(report);
  const toggle = () => {
    if (snapshot.translationEnabled) setTranslationEnabled(false).catch(report);
    // The engine refuses to start over a recording not saved yet: ask
    // first, then delete it explicitly.
    else if (recordingReady) setStartOver(true);
    else start();
  };
  const dropAndStart = () => {
    setStartOver(false);
    discardRecording()
      .then(() => setTranslationEnabled(true))
      .catch(report);
  };

  const act = (action: CauseAction) => {
    if (action.kind === "languages") setOpenTheirs((n) => n + 1);
    else if (action.kind === "retry") {
      // Off then on: a new connection at once, without waiting for the next try.
      setTranslationEnabled(false)
        .then(() => setTranslationEnabled(true))
        .catch(report);
    } else openSettingsWindow(action.section).catch(report);
  };
  const openAudio = () => act({ kind: "settings", section: "audio" });

  const classes = ["win", "mode", live ? "direct" : "", view.kind === "impossible" ? "impossible" : ""]
    .filter(Boolean)
    .join(" ");

  if (trying) {
    return (
      <div className={classes}>
        <TitleBar variant="main" />
        <main className="body mode-body" aria-label={t("tryVoice.inProgress")}>
          <ModeTabs />
          <Note>
            <p>{t("tryVoice.inProgress")}</p>
          </Note>
        </main>
      </div>
    );
  }

  return (
    <div className={classes}>
      <TitleBar variant="main" />
      <main className="body mode-body" aria-label={t(`modes.${snapshot.mode}`)}>
        <ModeTabs />
        <LanguagePicker
          pair={pair}
          recent={settings.recentLanguages}
          openTheirs={openTheirs}
          confirmChanges={snapshot.translationEnabled}
        />
        <div className="mode-cfg">
          {sameLanguage && !live && <SameLanguageNote />}
          {view.kind === "impossible" && <CallErrorCard cause={view.cause} onAction={act} />}
          {lastError && !modeShowsError(view, lastError) && (
            <Note tone="err" role="alert" onDismiss={() => setError(null)}>
              <p>{t(`errors.${lastError}`, { defaultValue: t("errors.unknown") })}</p>
            </Note>
          )}
          {snapshot.mode === "speak" && (
            <RecordingArea recording={snapshot.recording} onError={report} />
          )}
          {snapshot.mode === "call" && (
            <ScopeSelector
              value={settings.callScope}
              appCapture={devices.appCaptureSupported}
              onChange={(scope) => setCallScope(scope).catch(report)}
            />
          )}
          {assembly.voice && (
            <VoicePanel snapshot={snapshot} live={locked} onError={report} onOpenAudio={openAudio} />
          )}
          {assembly.listen && (
            <ListenPanel snapshot={snapshot} live={locked} lastError={lastError} onError={report} />
          )}
        </div>
        <div className="mode-act">
          {live && (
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
            disabled={snapshot.recording.saving}
            on={snapshot.translationEnabled}
            onToggle={toggle}
          />
        </div>
      </main>
      {startOver && (
        <StartOverConfirm onConfirm={dropAndStart} onCancel={() => setStartOver(false)} />
      )}
    </div>
  );
}
