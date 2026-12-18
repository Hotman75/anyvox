import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { People } from "../../ipc/types";
import { useEngine } from "../../state/engine";

interface FallbackNoteProps {
  state: People;
  /** Gives each person a voice again, without stopping the translation. */
  onRetry: () => void;
}

/**
 * Each person was to have a voice, but no longer does: why, and that the
 * translation goes on. Once closed, stays so until it gives up anew.
 */
export function FallbackNote({ state: { fallback }, onRetry }: FallbackNoteProps) {
  const { t } = useTranslation();
  const dismissed = useEngine((s) => s.fallbackDismissed);
  const dismiss = useEngine((s) => s.dismissFallback);

  if (fallback === null || dismissed) return null;
  return (
    <Note tone="warn" role="status" onDismiss={dismiss}>
      <p>{t(`voicePerPerson.fallback.${fallback}`)}</p>
      <button type="button" className="lien" onClick={onRetry}>
        {t("voicePerPerson.retry")}
      </button>
    </Note>
  );
}
