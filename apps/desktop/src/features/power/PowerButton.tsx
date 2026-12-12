import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import "./power.css";

interface PowerButtonProps {
  on: boolean;
  onToggle: () => void;
  disabled?: boolean;
  /** Smaller button shown under an error card. */
  small?: boolean;
}

/** The big round switch: power icon when off, stop square with a ring when on. */
export function PowerButton({ on, onToggle, disabled, small }: PowerButtonProps) {
  const { t } = useTranslation();
  const classes = ["go", on && !small ? "stop" : "", small ? "go-small" : ""]
    .filter(Boolean)
    .join(" ");
  return (
    <button
      type="button"
      className={classes}
      aria-label={t(on ? "call.stopLabel" : "call.startLabel")}
      aria-pressed={on}
      disabled={disabled}
      onClick={onToggle}
    >
      <Icon name={on && !small ? "stop" : "power"} />
    </button>
  );
}
