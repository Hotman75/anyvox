import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import "./power.css";

interface PowerButtonProps {
  on: boolean;
  onToggle: () => void;
  disabled?: boolean;
  /** Smaller button shown under an error card. */
  small?: boolean;
  /** Button of a start row ("listen" mode): smaller, the stop ring kept. */
  compact?: boolean;
  /** Names read out instead of "Start/Stop translating". */
  labels?: { start: string; stop: string };
}

/** The big round switch: power icon when off, stop square with a ring when on. */
export function PowerButton({ on, onToggle, disabled, small, compact, labels }: PowerButtonProps) {
  const { t } = useTranslation();
  const classes = [
    "go",
    on && !small ? "stop" : "",
    small ? "go-small" : "",
    small && on ? "on" : "",
    compact ? "go-compact" : "",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <button
      type="button"
      className={classes}
      aria-label={labels ? (on ? labels.stop : labels.start) : t(on ? "call.stopLabel" : "call.startLabel")}
      disabled={disabled}
      onClick={onToggle}
    >
      <Icon name={on && !small ? "stop" : "power"} />
    </button>
  );
}
