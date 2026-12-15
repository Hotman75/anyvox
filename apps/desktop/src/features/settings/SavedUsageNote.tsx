import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { dismissUsageReset } from "../../ipc/settings";
import type { SavedUsage } from "../../ipc/types";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

/**
 * Says that the figures leave out what was used before: not readable for
 * now (goes by itself), or reset (closed by the user).
 */
export function SavedUsageNote({ state }: { state: SavedUsage }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  return (
    <>
      <SectionError code={error} onDismiss={clear} />
      {state === "unread" && (
        <Note tone="warn" role="status">
          <p>{t("usage.saved.unread")}</p>
        </Note>
      )}
      {state === "reset" && (
        <Note tone="warn" role="status" onDismiss={() => run(dismissUsageReset())}>
          <p>{t("errors.usage_invalid")}</p>
        </Note>
      )}
    </>
  );
}
