import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { ImpossibleCause } from "../../lib/connection";
import { type CauseAction, CAUSES } from "./causes";
import "./call-error.css";

interface CallErrorCardProps {
  cause: ImpossibleCause;
  onAction: (action: CauseAction) => void;
  /** Under the start button: red text, centred, without the card around it. */
  inline?: boolean;
}

/** "Translation impossible": cause, the action that fixes it (if any), and a hint. */
export function CallErrorCard({ cause, onAction, inline = false }: CallErrorCardProps) {
  const { t } = useTranslation();
  const { icon, action } = CAUSES[cause];
  return (
    <div className={inline ? "carte-err inline" : "carte-err"} role="alert">
      <div className="tete">
        <Icon name="err" />
        <div>
          <h2>{t("call.impossible")}</h2>
          <p className="cause">{t(`causes.${cause}.cause`)}</p>
        </div>
      </div>
      {action && (
        <button type="button" className="btn" onClick={() => onAction(action)}>
          <Icon name={icon} />
          <span>{t(`causes.${cause}.action`)}</span>
        </button>
      )}
      <p className="autres">{t(`causes.${cause}.hint`)}</p>
    </div>
  );
}
