import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { setTranslationPaused } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import "./pause.css";

interface PauseButtonProps {
  /** Translation is paused: the button resumes it. */
  paused: boolean;
  /** Look of the place it sits in (main window or bubble). */
  className: string;
}

/**
 * Pauses translation for an aside, or resumes it. Its name says what
 * pressing it does; the state itself is told by the status next to it.
 */
export function PauseButton({ paused, className }: PauseButtonProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const label = t(paused ? "call.resumeLabel" : "call.pauseLabel");
  return (
    <button
      type="button"
      className={paused ? `${className} paused` : className}
      aria-label={label}
      title={label}
      onClick={() => void setTranslationPaused(!paused).catch((e: unknown) => setError(errorCode(e)))}
    >
      <Icon name={paused ? "play" : "pause"} />
    </button>
  );
}
