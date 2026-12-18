import { useTranslation } from "react-i18next";
import { setTranslationEnabled } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";

/** The settings hide the start bar: what still runs, and the way to stop it. */
export function LiveBand() {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  return (
    <div className="reg-direct" role="status">
      <i className="pt" />
      <span>{t("settings.live")}</span>
      <button
        type="button"
        className="btn sec"
        onClick={() => setTranslationEnabled(false).catch((e: unknown) => setError(errorCode(e)))}
      >
        {t("start.stop")}
      </button>
    </div>
  );
}
