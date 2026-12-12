import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

/**
 * Same language on both sides is allowed: the voice is re-spoken, not
 * translated. Display only; the voice choice link comes with the voices.
 */
export function SameLanguageNote() {
  const { t } = useTranslation();
  return (
    <Note className="bandeau">
      <p>{t("call.sameLanguage")}</p>
    </Note>
  );
}
