import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

/**
 * "Free or paid?": one line for each kind of key, then what Google's terms
 * say, folded under "Details".
 */
export function KeyTiersNote() {
  const { t } = useTranslation();
  return (
    <Note>
      <p>
        <b>{t("apiKey.compare.title")}</b>
      </p>
      <p>{t("apiKey.slotHint.free")}</p>
      <p>{t("apiKey.slotHint.paid")}</p>
      <details className="details-cle">
        <summary>{t("apiKey.compare.details")}</summary>
        <p>{t("apiKey.compare.paid")}</p>
        <p>{t("apiKey.compare.free")}</p>
        <p>{t("apiKey.compare.work")}</p>
        <p>
          <small>{t("apiKey.compare.asOf")}</small>
        </p>
      </details>
    </Note>
  );
}
