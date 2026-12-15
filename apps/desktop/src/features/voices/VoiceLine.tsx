import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { type VoiceEntry, voiceDetails } from "../../lib/voices";
import { PreviewButton } from "./PreviewButton";
import type { PreviewPhase } from "./useVoicePreview";

interface VoiceLineProps {
  entry: VoiceEntry;
  /** Gender in words; `null` when the service does not say. */
  genderText: string | null;
  selected: boolean;
  phase: PreviewPhase | null;
  onPreview: () => void;
  onChoose: () => void;
}

/** One voice of the list: a button to listen, a button to choose. */
export function VoiceLine({
  entry,
  genderText,
  selected,
  phase,
  onPreview,
  onChoose,
}: VoiceLineProps) {
  const { i18n } = useTranslation();
  const details = voiceDetails(entry, genderText, i18n.language);
  return (
    <li>
      <PreviewButton label={entry.label} phase={phase} onToggle={onPreview} />
      <button
        type="button"
        className="voix-choix"
        aria-pressed={selected}
        title={details || undefined}
        onClick={onChoose}
      >
        <span>
          <b>{entry.label}</b>
          {details && <small>{details}</small>}
        </span>
        {selected && <Icon name="check" />}
      </button>
    </li>
  );
}
