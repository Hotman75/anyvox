import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Separation, VoiceOption } from "../../ipc/types";
import { useEngine } from "../../state/engine";

interface FallbackNoteProps {
  option: VoiceOption;
  state: Separation;
}

/**
 * People were to be told apart, but no longer are: why, and that the
 * translation goes on. Once closed, stays so until it gives up anew.
 */
export function FallbackNote({ option, state: { fallback } }: FallbackNoteProps) {
  const { t } = useTranslation();
  const dismissed = useEngine((s) => s.fallbackDismissed[option]);
  const dismiss = useEngine((s) => s.dismissFallback);

  if (fallback === null || dismissed) return null;
  return (
    <Note tone="warn" role="status" onDismiss={() => dismiss(option)}>
      <p>{t(`voiceOptions.${option}.fallback.${fallback}`)}</p>
    </Note>
  );
}
