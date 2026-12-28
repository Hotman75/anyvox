import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { closeWindow, minimizeWindow } from "../../ipc/window";

/** Minimise and close, at the end of every title bar. */
export function WindowButtons() {
  const { t } = useTranslation();
  return (
    <>
      <button
        type="button"
        aria-label={t("titleBar.minimize")}
        title={t("titleBar.minimize")}
        onClick={() => void minimizeWindow()}
      >
        <Icon name="min" />
      </button>
      <button
        type="button"
        className="fermer"
        aria-label={t("titleBar.close")}
        title={t("titleBar.close")}
        onClick={() => void closeWindow()}
      >
        <Icon name="x" />
      </button>
    </>
  );
}
