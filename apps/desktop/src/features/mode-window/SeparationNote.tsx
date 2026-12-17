import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Separation } from "../../ipc/types";

interface SeparationNoteProps {
  separation: Separation;
  /** Another tab is looked at: nothing shown, but what was closed stays so. */
  hidden: boolean;
}

/**
 * Two voices were to be told apart, but no longer are: why, and that the
 * translation goes on. Once closed, stays so until it gives up anew.
 */
export function SeparationNote({ separation, hidden }: SeparationNoteProps) {
  const { t } = useTranslation();
  const [dismissed, setDismissed] = useState(false);
  const { fallback } = separation;

  useEffect(() => {
    if (fallback === null) setDismissed(false);
  }, [fallback]);

  if (fallback === null || dismissed || hidden) return null;
  return (
    <Note tone="warn" role="status" onDismiss={() => setDismissed(true)}>
      <p>{t(`separation.fallback.${fallback}`)}</p>
    </Note>
  );
}
