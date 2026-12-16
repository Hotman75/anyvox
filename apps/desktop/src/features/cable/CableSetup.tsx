import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { ErrorCode } from "../../ipc/types";
import { CableRestart } from "./CableRestart";
import { useCableSetup } from "./useCableSetup";
import "./cable.css";

/** Failures that trying again may not fix: the official page is the way out. */
const TO_OFFICIAL_PAGE: ErrorCode[] = ["cable_not_shipped", "cable_untrusted", "cable_failed"];

/**
 * Installs the missing virtual cable: with the package shipped with Anyvox,
 * or else from VB-Audio's page. Shown only where the cable is missing;
 * nothing until Windows has told where it stands.
 */
export function CableSetup() {
  const { t } = useTranslation();
  const about = useId();
  const { status, installing, justInstalled, error, install, openPage } = useCableSetup();
  if (!status || status.presence === "ready") return null;
  if (status.presence === "hidden") return <CableRestart justInstalled={justInstalled} />;
  const canInstall = status.shipped && status.presence === "absent";
  const toPage = !canInstall || (error !== null && TO_OFFICIAL_PAGE.includes(error));
  return (
    <div className="cable-setup">
      <p id={about}>{t(canInstall ? "cable.about" : "cable.aboutPage")}</p>
      <div className="cable-actions">
        {canInstall && (
          // Not `disabled`: the keyboard would lose its place.
          <button
            type="button"
            className="btn sec"
            aria-describedby={about}
            aria-disabled={installing}
            onClick={() => void install()}
          >
            {t(installing ? "cable.installing" : "cable.install")}
          </button>
        )}
        {toPage && (
          <button
            type="button"
            className={canInstall ? "btn ghost" : "btn sec"}
            aria-describedby={about}
            onClick={() => void openPage()}
          >
            {t("cable.openPage")}
          </button>
        )}
      </div>
      {error && (
        <p className="cable-error" role="alert">
          {t(`errors.${error}`, { defaultValue: t("errors.unknown") })}
        </p>
      )}
    </div>
  );
}
