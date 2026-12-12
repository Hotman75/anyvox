import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { setMode } from "../../ipc/engine";
import type { Snapshot } from "../../ipc/types";
import { languageNameInSentence } from "../../lib/languages";
import { LanguagePicker } from "../languages/LanguagePicker";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { TryVoiceIcon, TryVoiceStatus, tryVoiceView } from "./TryVoiceScene";
import "../power/power.css";
import "./try-voice.css";

const NO_LANGUAGES_ID = "try-no-languages";
const NO_KEY_ID = "try-no-key";

/**
 * "Try my voice": the user says a sentence and hears it translated in the
 * headphones once it is over. The engine switches to its own mode for it;
 * leaving the section (see `useSettingsSection`) or closing the window
 * switches back to the call mode, switched off.
 */
export function TryVoiceSection({ snapshot }: { snapshot: Snapshot }) {
  const { t, i18n } = useTranslation();
  const { error, clear, run } = useReportError();
  const active = snapshot.mode === "tryVoice";
  const pair = snapshot.settings.languages;
  const keyPresent = snapshot.apiKeyPresent;
  const view = tryVoiceView(snapshot);

  // Speak and Stop replace each other: the focus follows to the new one.
  const button = useRef<HTMLButtonElement>(null);
  const focusNext = useRef(false);
  useEffect(() => {
    if (!focusNext.current) return;
    focusNext.current = false;
    button.current?.focus();
  }, [active]);
  const switchTo = (mode: "call" | "tryVoice") => {
    focusNext.current = true;
    run(setMode(mode));
  };

  const language = pair ? languageNameInSentence(pair.theirs, i18n.language) : "";
  const reasons = [!pair && NO_LANGUAGES_ID, !keyPresent && NO_KEY_ID].filter(Boolean).join(" ");

  return (
    <section aria-labelledby="try-title">
      <h1 id="try-title">{t("settings.nav.tryVoice")}</h1>
      <p className="intro">{t("tryVoice.intro")}</p>
      <div className="essai">
        <LanguagePicker pair={pair} recent={snapshot.settings.recentLanguages} />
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
            <button ref={button} type="button" className="btn sec" onClick={() => switchTo("call")}>
              <Icon name="stop" />
              {t("tryVoice.stop")}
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
        <div role="status">
          {active && snapshot.tryVoice.tooLong && (
            <Note tone="warn">
              {t("tryVoice.tooLong", { seconds: snapshot.tryVoice.maxSentenceSecs })}
            </Note>
          )}
        </div>
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
