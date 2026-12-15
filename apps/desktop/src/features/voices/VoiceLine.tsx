import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { type VoiceEntry, voiceDetails } from "../../lib/voices";
import "../../components/ui/star.css";
import { PreviewButton } from "./PreviewButton";
import type { PreviewPhase } from "./useVoicePreview";

/** Columns of a line, in the order of its buttons. */
export const LISTEN = 0;
export const CHOOSE = 1;
export const STAR = 2;

interface VoiceLineProps {
  entry: VoiceEntry;
  /** Gender in words; `null` when the service does not say. */
  genderText: string | null;
  selected: boolean;
  favorite: boolean;
  phase: PreviewPhase | null;
  /** Column of the list's only tab stop; `null` when on another line. */
  tabColumn: number | null;
  /** The button of `column` took the focus. */
  onFocusColumn: (column: number) => void;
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
  tabColumn,
  onFocusColumn,
  onPreview,
  onToggleFavorite,
  onChoose,
}: VoiceLineProps) {
  const { t, i18n } = useTranslation();
  const details = voiceDetails(entry, genderText, i18n.language);
  const tabIndex = (column: number) => (column === tabColumn ? 0 : -1);
  return (
    <div role="row" className="voix-ligne">
      <div role="gridcell" onFocus={() => onFocusColumn(LISTEN)}>
        <PreviewButton
          label={entry.label}
          phase={phase}
          onToggle={onPreview}
          tabIndex={tabIndex(LISTEN)}
        />
      </div>
      <div role="gridcell" className="voix-nom" onFocus={() => onFocusColumn(CHOOSE)}>
        <button
          type="button"
          className="voix-choix"
          aria-pressed={selected}
          title={details || undefined}
          tabIndex={tabIndex(CHOOSE)}
          onClick={onChoose}
        >
          <span>
            <b>{entry.label}</b>
            {details && <small>{details}</small>}
          </span>
          {selected && <Icon name="check" />}
        </button>
      </div>
      <div role="gridcell" onFocus={() => onFocusColumn(STAR)}>
        <button
          type="button"
          className={favorite ? "star on" : "star"}
          aria-label={t("voices.favorite", { voice: entry.label })}
          aria-pressed={favorite}
          title={t(favorite ? "voices.favoriteRemove" : "voices.favoriteAdd")}
          tabIndex={tabIndex(STAR)}
          onClick={onToggleFavorite}
        >
          <Icon name="star" />
        </button>
      </div>
    </div>
  );
}
