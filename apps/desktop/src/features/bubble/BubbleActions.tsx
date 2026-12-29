import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { showMainWindow } from "../../ipc/window";
import { useEngine } from "../../state/engine";
import { PauseButton } from "../pause/PauseButton";
import { SubtitlesButton } from "./SubtitlesButton";
import { TypedButton } from "./TypedButton";

interface BubbleActionsProps {
  /** Translation is on. */
  on: boolean;
  /** Translation is paused. */
  paused?: boolean;
  /**
   * Nothing can start from here: the main button opens the main window, and
   * the way back needs no button of its own.
   */
  opensMain: boolean;
}

/**
 * End of the bubble: subtitles, typed translation, pause or resume while translating,
 * start or stop translating, then back to the main window.
 */
export function BubbleActions({ on, paused = false, opensMain }: BubbleActionsProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const report = (e: unknown) => setError(errorCode(e));
  const back = () => void showMainWindow().catch(report);

  const action = t(on ? "call.stopLabel" : "call.startLabel");

  // The main button keeps its place whatever it does, and so the focus.
  return (
    <>
      {!opensMain && <SubtitlesButton />}
      {!opensMain && <TypedButton />}
      {on && !opensMain && <PauseButton paused={paused} className="pp" />}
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
          aria-label={action}
          title={action}
          onClick={() => void setTranslationEnabled(!on).catch(report)}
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
    </>
  );
}
