import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { showMainWindow } from "../../ipc/window";
import { laneInputOf } from "../../lib/laneView";
import { languageBadge, languageName } from "../../lib/languages";
import { modeView } from "../../lib/modeView";
import { LanguageFlag } from "../languages/LanguageFlag";
import { useEngine } from "../../state/engine";
import { BubbleModes } from "./BubbleModes";
import { BubbleStatus } from "./BubbleStatus";
import { bubbleTone, bubbleView } from "./bubbleView";
import { useFitWindow } from "./useFitWindow";
import "./bubble.css";

/** Room around the bubble for its shadow (CSS pixels, see bubble.css). */
const MARGIN = 10;

/** Class on <html> that makes the page see-through around the bubble. */
const PAGE_CLASS = "view-bubble";

/**
 * Floating bubble: a small window above the others, moved by dragging it
 * anywhere. The engine goes on while it replaces the main window.
 */
export function BubbleWindow() {
  const { t, i18n } = useTranslation();
  const snapshot = useEngine((s) => s.snapshot);
  const setError = useEngine((s) => s.setError);
  const lastError = useEngine((s) => s.lastError);
  const bubble = useRef<HTMLDivElement>(null);

  useEffect(() => {
    document.documentElement.classList.add(PAGE_CLASS);
    return () => document.documentElement.classList.remove(PAGE_CLASS);
  }, []);
  useFitWindow(bubble, MARGIN);

  const back = () => void showMainWindow().catch((e: unknown) => setError(errorCode(e)));

  // The engine refused to start over a recording not saved yet (reported
  // as an event): saving or deleting it happens in the main window.
  // The error is cleared once handled, so the next refusal triggers again.
  useEffect(() => {
    if (lastError !== "recording_pending") return;
    setError(null);
    void showMainWindow().catch((e: unknown) => setError(errorCode(e)));
  }, [lastError, setError]);

  if (!snapshot) {
    return (
      <div className="bulle-page">
        <div ref={bubble} className="bulle" role="toolbar" aria-label={t("bubble.label")} aria-busy="true" data-tauri-drag-region />
      </div>
    );
  }

  const view = bubbleView(
    modeView(snapshot.assembly, laneInputOf(snapshot)),
    snapshot.mode === "speak" &&
      snapshot.settings.speakOutput.kind === "file" &&
      snapshot.recording.state === "ready",
  );
  const pair = snapshot.settings.languages;
  const on = snapshot.translationEnabled;
  const toggle = () =>
    void setTranslationEnabled(!on).catch((e: unknown) => setError(errorCode(e)));

  const direction = pair
    ? t("call.direction", {
        from: languageName(pair.mine, i18n.language),
        to: languageName(pair.theirs, i18n.language),
      })
    : undefined;
  const tone = bubbleTone(view);
  // Nothing to start from here: the main button opens the main window.
  const opensMain = view.kind === "blocked" && !on;

  return (
    <div className="bulle-page">
      <div
        ref={bubble}
        className={tone ? `bulle ${tone}` : "bulle"}
        role="toolbar"
        aria-label={t("bubble.label")}
        data-tauri-drag-region
      >
        <span className="grip" data-tauri-drag-region>
          <Icon name="drag" />
        </span>
        {pair && (
          <span className="lp" role="img" aria-label={direction} data-tauri-drag-region>
            <LanguageFlag code={pair.mine} />{languageBadge(pair.mine)}
            <Icon name="arrow" />
            <LanguageFlag code={pair.theirs} />{languageBadge(pair.theirs)}
          </span>
        )}
        <BubbleStatus view={view} elapsedMs={snapshot.translationElapsedMs} />
        <BubbleModes
          mode={snapshot.mode === "tryVoice" ? null : snapshot.mode}
          scope={snapshot.settings.callScope}
          appCapture={snapshot.devices.appCaptureSupported}
        />
        {opensMain ? (
          <button
            type="button"
            className="pb start"
            aria-label={t("bubble.openMain")}
            title={t("bubble.openMain")}
            onClick={back}
          >
            <Icon name="ext" />
          </button>
        ) : (
          <button
            type="button"
            className={on ? "pb stop" : "pb start"}
            aria-label={t(on ? "call.stopLabel" : "call.startLabel")}
            aria-pressed={on}
            title={t(on ? "call.stopLabel" : "call.startLabel")}
            onClick={toggle}
          >
            <Icon name={on ? "stop" : "power"} />
          </button>
        )}
        {!opensMain && (
          <button
            type="button"
            className="retour"
            aria-label={t("bubble.backToMain")}
            title={t("bubble.backToMain")}
            onClick={back}
          >
            <Icon name="ext" />
          </button>
        )}
      </div>
    </div>
  );
}
