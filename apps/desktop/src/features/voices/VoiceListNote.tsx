import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { VoiceListState } from "./useVoiceList";

interface VoiceListNoteProps {
  hasKey: boolean;
  list: VoiceListState;
  onOpenKey: () => void;
}

/** Why the voice list is not there, and what to do; nothing otherwise. */
export function VoiceListNote({ hasKey, list, onOpenKey }: VoiceListNoteProps) {
  const { t } = useTranslation();
  if (!hasKey) {
    return (
      <Note>
        <p>{t("voices.noKey")}</p>
        <button type="button" className="lien" onClick={onOpenKey}>
          {t("voices.addKey")}
        </button>
      </Note>
    );
  }
  if (list.error === null) return null;
  return (
    <Note tone="err" role="alert">
      <p>
        {t("voices.listError")} {t(`errors.${list.error}`, { defaultValue: t("errors.unknown") })}
      </p>
      <button type="button" className="lien" onClick={list.retry}>
        {t("voices.retry")}
      </button>
    </Note>
  );
}
