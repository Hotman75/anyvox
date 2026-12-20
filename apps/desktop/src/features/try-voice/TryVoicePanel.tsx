import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { finishTryVoice, setMode } from "../../ipc/engine";
import type { Mode, Snapshot } from "../../ipc/types";
import { languageNameInSentence } from "../../lib/languages";
import { outputView } from "../devices/outputView";
import { LanguagePicker } from "../languages/LanguagePicker";
import { TryVoiceIcon, TryVoiceStatus, tryVoiceView } from "./TryVoiceScene";
import "../power/power.css";
import "./try-voice.css";

const NO_LANGUAGES_ID = "try-no-languages";
const NO_KEY_ID = "try-no-key";

interface TryVoicePanelProps {
  snapshot: Snapshot;
  /** Runs a command, reporting its failure where the panel is shown. */
  run: (action: Promise<unknown>) => void;
  /** Told of each switch asked, before the engine confirms it. */
  onSwitch?: (mode: Mode) => void;
}

/**
 * Languages, speak button and status of "try my voice", shown by the
 * settings section and by the first-use walkthrough. Stop ends the recording,
 * whose translation then plays; from there, or when the session is blocked,
 * the button gives the try up. Whoever shows it
 * switches the engine back to the call mode when it goes away.
 */
export function TryVoicePanel({ snapshot, run, onSwitch }: TryVoicePanelProps) {
  const { t, i18n } = useTranslation();
  const active = snapshot.mode === "tryVoice";
  const pair = snapshot.settings.languages;
  const keyPresent = snapshot.apiKeyPresent;
  const view = tryVoiceView(snapshot);

  // Speak and Stop replace each other: the focus follows to the new one,
  // unless the user has moved it meanwhile (a try ends by itself).
  const button = useRef<HTMLButtonElement>(null);
  // Set from the first use on, as a recording may end by itself.
  const focusNext = useRef(false);
  useEffect(() => {
    if (!focusNext.current) return;
    const focused = document.activeElement;
    if (!focused || focused === document.body) button.current?.focus();
  }, [active]);
  const switchTo = (mode: Mode) => {
    focusNext.current = true;
    onSwitch?.(mode);
    run(setMode(mode));
  };
  const finish = () => {
    focusNext.current = true;
    run(finishTryVoice());
  };

  const { outcome } = snapshot.sentence;
  const failed = outcome === "noSpeech" || outcome === "noTranslation" ? outcome : null;
  const language = pair ? languageNameInSentence(pair.theirs, i18n.language) : "";
  const reasons = [!pair && NO_LANGUAGES_ID, !keyPresent && NO_KEY_ID].filter(Boolean).join(" ");

  return (
    <div className="essai">
      <LanguagePicker
        pair={pair}
        recent={snapshot.settings.recentLanguages}
        favorites={snapshot.settings.favoriteLanguages}
      />
      <div className="essai-scene">
        {view.kind === "ready" ? (
          <button
            ref={button}
            type="button"
            className="go essai-go"
            aria-label={t("tryVoice.start")}
            aria-describedby={reasons || undefined}
            disabled={!pair || !keyPresent}
            onClick={() => switchTo("tryVoice")}
          >
            <Icon name="mic" />
          </button>
        ) : (
          <TryVoiceIcon view={view} />
        )}
        <TryVoiceStatus view={view} language={language} />
        {active && (
          <button
            ref={button}
            type="button"
            className="btn sec"
            onClick={(event) => {
              if (view.kind === "listening") finish();
              // The second click of a double click on Stop must not cancel.
              else if (event.detail < 2) switchTo("call");
            }}
          >
            <Icon name="stop" />
            {t(view.kind === "translating" ? "tryVoice.cancel" : "tryVoice.stop")}
          </button>
        )}
      </div>
      {!pair && (
        <Note>
          <span id={NO_LANGUAGES_ID}>{t("tryVoice.noLanguages")}</span>
        </Note>
      )}
      {!keyPresent && (
        <Note>
          <span id={NO_KEY_ID}>{t("tryVoice.noKey")}</span>
        </Note>
      )}
      {outputView(snapshot, "listen").kind === "defaultIsCable" && (
        <Note tone="warn">{t("output.defaultIsCable")}</Note>
      )}
      <div role="status">
        {active && snapshot.sentence.tooLong && (
          <Note tone="warn">
            {t("tryVoice.tooLong", { seconds: snapshot.sentence.maxSentenceSecs })}
          </Note>
        )}
        {!active && failed && <Note tone="warn">{t(`tryVoice.${failed}`)}</Note>}
      </div>
    </div>
  );
}
