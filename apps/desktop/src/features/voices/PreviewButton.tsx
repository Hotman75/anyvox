import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

interface PreviewButtonProps {
  /** Name of the voice, as shown. */
  label: string;
  playing: boolean;
  onToggle: () => void;
  disabled?: boolean;
  className?: string;
}

/** Round button that plays a voice, then stops it. */
export function PreviewButton({
  label,
  playing,
  onToggle,
  disabled = false,
  className,
}: PreviewButtonProps) {
  const { t } = useTranslation();
  const text = t(playing ? "voices.stop" : "voices.play", { voice: label });
  return (
    <button
      type="button"
      className={className ? `ecoute ${className}` : "ecoute"}
      aria-label={text}
      title={text}
      disabled={disabled}
      onClick={onToggle}
    >
      <Icon name={playing ? "stop" : "play"} />
    </button>
  );
}
