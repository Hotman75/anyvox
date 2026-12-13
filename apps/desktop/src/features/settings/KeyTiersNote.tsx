import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

/** "Free or paid?": what each kind of key means, after Google's terms. */
export function KeyTiersNote() {
  const { t } = useTranslation();
  return (
    <Note>
      <p>
        <b>{t("apiKey.compare.title")}</b>
      </p>
      <p>{t("apiKey.compare.paid")}</p>
      <p>{t("apiKey.compare.free")}</p>
      <p>{t("apiKey.compare.work")}</p>
      <p>
        <small>{t("apiKey.compare.asOf")}</small>
      </p>
    </Note>
  );
}
