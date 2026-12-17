import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { PreviewPhase } from "./useVoicePreview";

interface PreviewButtonProps {
  /** Name of the voice, as shown. */
  label: string;
  /** `null` when this voice is not listened to. */
  phase: PreviewPhase | null;
  onToggle: () => void;
  disabled?: boolean;
  className?: string;
  /** Inside the list, whose arrows reach it. */
  tabIndex?: number;
}

/** What a press does, by phase. */
const ACTION = { preparing: "voices.cancel", playing: "voices.stop" } as const;

/** Round button that plays a voice, then cancels or stops it. */
export function PreviewButton({
  label,
  phase,
  onToggle,
  disabled = false,
  className,
  tabIndex,
}: PreviewButtonProps) {
  const { t } = useTranslation();
  const text = t(phase ? ACTION[phase] : "voices.play", { voice: label });
  return (
    <button
      type="button"
      className={className ? `voix-ecouter ${className}` : "voix-ecouter"}
      aria-label={text}
      title={text}
      tabIndex={tabIndex}
      aria-busy={phase === "preparing"}
      disabled={disabled}
      onClick={onToggle}
    >
      {phase === "preparing" ? (
        <i className="spin" aria-hidden="true" />
      ) : (
        <Icon name={phase === "playing" ? "stop" : "play"} />
      )}
    </button>
  );
}
