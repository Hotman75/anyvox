import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

interface StepFooterProps {
  onBack: () => void;
  /** Error of the last command of the step, shown above the buttons. */
  alert?: ReactNode;
  /** The step's own buttons, after "Back". */
  children: ReactNode;
}

/** "Back" then the step's buttons, at the bottom of the window. */
export function StepFooter({ onBack, alert, children }: StepFooterProps) {
  const { t } = useTranslation();
  return (
    <>
      {alert && <div className="onb-erreur">{alert}</div>}
      <div className="onb-pied">
        <button type="button" className="btn sec" onClick={onBack}>
          <Icon name="back" />
          {t("onboarding.actions.back")}
        </button>
        {children}
      </div>
    </>
  );
}
