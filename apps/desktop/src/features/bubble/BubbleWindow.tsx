import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { errorCode } from "../../ipc/errors";
import { showMainWindow } from "../../ipc/window";
import { currentError } from "../../lib/currentError";
import { hearsOthers } from "../../lib/hearsOthers";
import { laneInputOf } from "../../lib/laneView";
import { modeView } from "../../lib/modeView";
import { untranslatedView } from "../../lib/untranslated";
import { useEngine } from "../../state/engine";
import { rolesOf } from "../languages/languageRoles";
import { BubbleLanguagePanel } from "./BubbleLanguagePanel";
import { bubbleNotice } from "./bubbleNotice";
import { bubbleTone, bubbleView } from "./bubbleView";
import { CompactBubble } from "./compact/CompactBubble";
import { FullBubble } from "./FullBubble";
import { useBubbleLanguages } from "./useBubbleLanguages";
import { useFitWindow } from "./useFitWindow";
import { usePanelPlacement } from "./usePanelPlacement";
import { usePassingError } from "./usePassingError";
import { useToolbarArrows } from "./useToolbarArrows";
import "./bubble.css";

/** Room around the bubble for its shadow (CSS pixels, see bubble.css). */
const MARGIN = 10;

/** Gap between the bubble and its language panel (CSS pixels, see bubble-languages.css). */
const PANEL_GAP = 6;

/** The one way each mode translates; in a call, who is translated tells. */
const DIRECTIONS = {
  call: null,
  listen: "inbound",
  speak: "outbound",
  tryVoice: "outbound",
} as const;

/** Class on <html> that makes the page see-through around the bubble. */
const PAGE_CLASS = "view-bubble";

/**
 * Floating bubble: a small window above the others, moved by dragging it
 * anywhere. The engine goes on while it replaces the main window. Its look,
 * full or compact, is a setting.
 */
export function BubbleWindow() {
  const { t } = useTranslation();
  const snapshot = useEngine((s) => s.snapshot);
  const setError = useEngine((s) => s.setError);
  const lastError = useEngine((s) => s.lastError);
  const error = useEngine(currentError);
  // The bubble and its language panel: the window fits both.
  const stack = useRef<HTMLDivElement>(null);
  const bubble = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const languages = useBubbleLanguages(
    snapshot?.settings.languages ?? null,
    snapshot?.translationEnabled ?? false,
  );
  // No room under the bubble on its screen: the panel opens above it, and
  // the window grows upwards while the bubble stays put.
  const placement = usePanelPlacement(
    languages.open !== null || languages.pending !== null,
    panel,
    PANEL_GAP,
  );

  usePassingError();
  const onArrows = useToolbarArrows(bubble);

  useEffect(() => {
    document.documentElement.classList.add(PAGE_CLASS);
    return () => document.documentElement.classList.remove(PAGE_CLASS);
  }, []);
  const raised = useFitWindow(stack, MARGIN, snapshot !== null, placement === "above" ? bubble : null);
  // The bubble sits at the window's bottom edge while the panel is above,
  // and until the window has come back down.
  const pageClass = placement === "above" || raised ? "bulle-page haut" : "bulle-page";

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
        <div ref={stack} className="bulle-pile">
          <div
            className="bulle"
            role="toolbar"
            aria-label={t("bubble.label")}
            aria-busy="true"
            data-tauri-drag-region
          />
        </div>
      </div>
    );
  }

  const compact = snapshot.settings.bubbleStyle === "compact";
  const mode = modeView(snapshot.assembly, laneInputOf(snapshot));
  const view = bubbleView(
    mode,
    snapshot.mode === "speak" &&
      snapshot.settings.speakOutput.kind === "file" &&
      snapshot.recording.state === "ready",
    untranslatedView(snapshot)?.ways[0] ?? null,
    bubbleNotice(snapshot, mode, error, !compact && hearsOthers(snapshot, snapshot.mode)),
  );
  const direction = DIRECTIONS[snapshot.mode];
  const Content = compact ? CompactBubble : FullBubble;
  const look = ["bulle", compact && "compacte", bubbleTone(view)].filter(Boolean).join(" ");
  // Nothing to start from here, or first use not finished (no consent yet):
  // the main button opens the main window.
  const opensMain =
    !snapshot.translationEnabled &&
    (view.kind === "blocked" || !snapshot.settings.onboardingDone);

  return (
    <div className={pageClass}>
      <div ref={stack} className={placement === "above" ? "bulle-pile haut" : "bulle-pile"}>
        <div
          ref={bubble}
          className={look}
          role="toolbar"
          aria-label={t("bubble.label")}
          data-tauri-drag-region
          onKeyDown={onArrows}
        >
          <Content
            snapshot={snapshot}
            view={view}
            languages={languages}
            direction={direction}
            idleStopped={lastError === "idle_stopped"}
            opensMain={opensMain}
          />
        </div>
        <BubbleLanguagePanel
          languages={languages}
          roles={rolesOf(direction)}
          recent={snapshot.settings.recentLanguages}
          favorites={snapshot.settings.favoriteLanguages}
          panelRef={panel}
          placement={placement}
        />
      </div>
    </div>
  );
}
