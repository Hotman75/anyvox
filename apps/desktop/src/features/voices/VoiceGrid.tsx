import { type Ref, useState } from "react";
import { useTranslation } from "react-i18next";
import type { VoiceEntry } from "../../lib/voices";
import { useGenderText } from "./useGenderText";
import type { PreviewPhase } from "./useVoicePreview";
import { CHOOSE, VoiceLine } from "./VoiceLine";

interface VoiceGridProps {
  ref: Ref<HTMLDivElement>;
  /** Prefix of the ids of the headings. */
  id: string;
  label: string;
  /** Favorites, listed first under their heading; may be empty. */
  favoriteLines: VoiceEntry[];
  lines: VoiceEntry[];
  selected: string | null;
  isFavorite: (voice: string) => boolean;
  phaseOf: (voice: string) => PreviewPhase | null;
  onPreview: (voice: string) => void;
  onToggleFavorite: (voice: string) => void;
  onChoose: (voice: string) => void;
}

/** A line: a favorite is also among all the voices, on another line. */
const lineId = (part: "favorites" | "all", entry: VoiceEntry) => `${part}:${entry.voice.name}`;

/**
 * Lines of the voice list, as a grid: one tab stop in all, on the button
 * last focused (at first, the one that chooses the first voice). `VoiceMenu`
 * moves the focus with the arrows.
 */
export function VoiceGrid({
  ref,
  id,
  label,
  favoriteLines,
  lines,
  selected,
  isFavorite,
  phaseOf,
  onPreview,
  onToggleFavorite,
  onChoose,
}: VoiceGridProps) {
  const { t } = useTranslation();
  const genderText = useGenderText();
  const [last, setLast] = useState<{ line: string; column: number } | null>(null);

  const ids = [
    ...favoriteLines.map((e) => lineId("favorites", e)),
    ...lines.map((e) => lineId("all", e)),
  ];
  // The line last focused may be gone (a search, a filter).
  const stop =
    last && ids.includes(last.line) ? last : { line: ids[0], column: CHOOSE };

  const row = (part: "favorites" | "all") => (entry: VoiceEntry) => {
    const { name } = entry.voice;
    const line = lineId(part, entry);
    return (
      <VoiceLine
        key={name}
        entry={entry}
        genderText={entry.gender ? genderText(entry.gender) : null}
        selected={name === selected}
        favorite={isFavorite(name)}
        phase={phaseOf(name)}
        tabColumn={stop.line === line ? stop.column : null}
        onFocusColumn={(column) => setLast({ line, column })}
        onPreview={() => onPreview(name)}
        onToggleFavorite={() => onToggleFavorite(name)}
        onChoose={() => onChoose(name)}
      />
    );
  };

  const grouped = favoriteLines.length > 0;
  return (
    <div className="list" role="grid" aria-label={label} ref={ref}>
      {grouped && (
        <>
          {/* A grid holds rows only: the headings name their groups. */}
          <h4 id={`${id}-favorites`} aria-hidden="true">
            {t("voices.favorites")}
          </h4>
          <div role="rowgroup" aria-labelledby={`${id}-favorites`}>
            {favoriteLines.map(row("favorites"))}
          </div>
          <h4 id={`${id}-all`} aria-hidden="true">
            {t("voices.all")}
          </h4>
        </>
      )}
      <div role="rowgroup" aria-labelledby={grouped ? `${id}-all` : undefined}>
        {lines.map(row("all"))}
      </div>
    </div>
  );
}
