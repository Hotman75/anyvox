import { useId, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { ErrorCode } from "../../ipc/types";
import { CableAlert } from "./CableAlert";
import { CableRestart } from "./CableRestart";
import type { CableSetupState } from "./useCableSetup";
import "./cable.css";

/** Failures that trying again may not fix: the official page is the way out. */
const TO_OFFICIAL_PAGE: ErrorCode[] = ["cable_not_shipped", "cable_untrusted", "cable_failed"];

interface CablePanelProps {
  setup: CableSetupState;
  /** Another way out, on the line of the buttons; shown in any case. */
  more?: ReactNode;
  /** Little room: the essential only. */
  short?: boolean;
}

/**
 * Installs the missing virtual cable: with the package shipped with Anyvox,
 * or else from VB-Audio's page. Nothing until Windows has told where it
 * stands.
 */
export function CablePanel({ setup, more, short = false }: CablePanelProps) {
  const { t } = useTranslation();
  const about = useId();
  const { status, installing, justInstalled, error, install, openPage } = setup;
  if (!status || status.presence === "ready") return more;
  if (status.presence === "hidden") {
    return (
      <>
        <CableRestart justInstalled={justInstalled} short={short} />
        {more}
      </>
    );
  }
  const canInstall = status.shipped && status.presence === "absent";
  const toPage = !canInstall || (error !== null && TO_OFFICIAL_PAGE.includes(error));
  const text = canInstall ? "about" : "aboutPage";
  return (
    <div className="cable-setup">
      <p id={about}>{t(short ? `cable.${text}Short` : `cable.${text}`)}</p>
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
        {more}
      </div>
      {error && <CableAlert code={error} />}
    </div>
  );
}
