import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { ErrorCode } from "../../ipc/types";

/** Translated error of a settings command, or nothing. */
export function SectionError({ code, onDismiss }: { code: ErrorCode | null; onDismiss: () => void }) {
  const { t } = useTranslation();
  if (!code) return null;
  return (
    <Note tone="err" role="alert" onDismiss={onDismiss}>
      <p>{t(`errors.${code}`, { defaultValue: t("errors.unknown") })}</p>
    </Note>
  );
}
