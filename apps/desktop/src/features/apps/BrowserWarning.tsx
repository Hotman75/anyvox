import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

/**
 * A browser's sound is lowered as a whole, every tab included: Windows
 * gives one volume per application.
 */
export function BrowserWarning() {
  const { t } = useTranslation();
  return (
    <Note tone="warn" className="apps-browser">
      <p>
        <b>{t("listen.browserWarningTitle")}</b> {t("listen.browserWarning")}
      </p>
    </Note>
  );
}
