import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { type VoiceEntry, voiceDetails } from "../../lib/voices";
import "../../components/ui/star.css";
import { PreviewButton } from "./PreviewButton";
import type { PreviewPhase } from "./useVoicePreview";

interface VoiceLineProps {
  entry: VoiceEntry;
  /** Gender in words; `null` when the service does not say. */
  genderText: string | null;
  selected: boolean;
  favorite: boolean;
  phase: PreviewPhase | null;
  onPreview: () => void;
  onToggleFavorite: () => void;
  onChoose: () => void;
}

/** One voice of the list: buttons to listen, to choose and to star it. */
export function VoiceLine({
  entry,
  genderText,
  selected,
  favorite,
  phase,
  onPreview,
  onToggleFavorite,
  onChoose,
}: VoiceLineProps) {
  const { t, i18n } = useTranslation();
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
      <button
        type="button"
        className={favorite ? "star on" : "star"}
        aria-label={t("voices.favorite", { voice: entry.label })}
        aria-pressed={favorite}
        title={t(favorite ? "voices.favoriteRemove" : "voices.favoriteAdd")}
        onClick={onToggleFavorite}
      >
        <Icon name="star" />
      </button>
    </li>
  );
}
