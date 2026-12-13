import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Switch } from "../../components/ui/Switch";
import "./speak.css";

interface EchoGuardSwitchProps {
  /** The microphone closes while the translation plays (the engine's setting). */
  echoGuard: boolean;
  onChange: (echoGuard: boolean) => void;
}

/**
 * "I'm listening with headphones": on, the microphone stays open while the
 * translation plays; off (the default), it closes so it does not pick the
 * translation up again. Changeable while translating.
 */
export function EchoGuardSwitch({ echoGuard, onChange }: EchoGuardSwitchProps) {
  const { t } = useTranslation();
  const labelId = useId();
  const hintId = useId();
  const headphones = !echoGuard;
  return (
    <div className="echo" role="group" aria-labelledby={labelId} aria-describedby={hintId}>
      <div className="echo-r">
        <span id={labelId} className="echo-l">
          {t("speak.echoGuard.label")}
        </span>
        <Switch labelledBy={labelId} checked={headphones} onChange={(on) => onChange(!on)} />
      </div>
      <small id={hintId} className="echo-n">
        {t(headphones ? "speak.echoGuard.onHint" : "speak.echoGuard.hint")}
      </small>
    </div>
  );
}
