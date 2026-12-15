import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

/** Id of the sentence telling what "Continue" waits for. */
export const MISSING_ID = "onb-missing";

interface StepFooterProps {
  onBack: () => void;
  /** Leaves the walkthrough for now; no "Later" without it. */
  onLater?: () => void;
  /** What "Continue" waits for, said above the buttons (`MISSING_ID`). */
  missing?: string | null;
  /** Error of the last command of the step, shown above the buttons. */
  alert?: ReactNode;
  /** The step's own buttons, after "Back". */
  children: ReactNode;
}

/** "Back", "Later" then the step's buttons, at the bottom of the window. */
export function StepFooter({ onBack, onLater, missing, alert, children }: StepFooterProps) {
  const { t } = useTranslation();
  return (
    <>
      {alert && <div className="onb-erreur">{alert}</div>}
      {missing && (
        <p className="onb-manque" id={MISSING_ID}>
          {missing}
        </p>
      )}
      <div className="onb-pied">
        <button type="button" className="btn sec" onClick={onBack}>
          <Icon name="back" />
          {t("onboarding.actions.back")}
        </button>
        {onLater && (
          <button type="button" className="btn sec" onClick={onLater}>
            {t("onboarding.actions.later")}
          </button>
        )}
        {children}
      </div>
    </>
  );
}
