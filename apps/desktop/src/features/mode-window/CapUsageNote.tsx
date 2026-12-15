import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Snapshot } from "../../ipc/types";

interface CapUsageNoteProps {
  snapshot: Snapshot;
  /** Closes the message about a reset. */
  onDismissReset: () => void;
}

/**
 * The monthly cap stops translation, but past usage is missing from the
 * count: the cap comes later than expected. Only for a paid key with such a
 * cap, and never with an amount. Nothing is refused.
 */
export function CapUsageNote({ snapshot, onDismissReset }: CapUsageNoteProps) {
  const { t } = useTranslation();
  const { savedUsage, settings, apiKeys } = snapshot;
  const capStops =
    apiKeys.active === "paid" && settings.stopAtCap && (settings.monthlyCapUsdMicros ?? 0) > 0;
  if (!capStops || savedUsage === "read") return null;
  return savedUsage === "unread" ? (
    <Note role="status">
      <p>{t("usage.saved.capUnread")}</p>
    </Note>
  ) : (
    <Note role="status" onDismiss={onDismissReset}>
      <p>{t("usage.saved.capReset")}</p>
    </Note>
  );
}
