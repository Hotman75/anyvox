import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import { Select } from "../../components/ui/Select";
import { type Accent, ANY_ACCENT } from "../../lib/voiceAccents";
import { ANY_GENDER } from "../../lib/voices";
import { useGenderText } from "./useGenderText";

interface VoiceFiltersProps {
  /** Genders and accents found in the list; one alone filters nothing. */
  genders: string[];
  gender: string;
  onGender: (gender: string) => void;
  accents: Accent[];
  accent: string;
  onAccent: (accent: string) => void;
}

/** Filters of the voice list, each shown only when it has a choice to offer. */
export function VoiceFilters({
  genders,
  gender,
  onGender,
  accents,
  accent,
  onAccent,
}: VoiceFiltersProps) {
  const { t } = useTranslation();
  const genderText = useGenderText();
  const accentId = useId();
  if (genders.length < 2 && accents.length < 2) return null;
  return (
    <div className="voix-filtres">
      {genders.length > 1 && (
        <Segmented
          role="radiogroup"
          className="genres"
          label={t("voices.genderFilter")}
          value={gender}
          onChange={onGender}
          options={[
            { value: ANY_GENDER, label: t("voices.anyGender") },
            ...genders.map((value) => ({ value, label: genderText(value) })),
          ]}
        />
      )}
      {accents.length > 1 && (
        <>
          <span id={accentId} className="sr-only-text">
            {t("voices.accentFilter")}
          </span>
          <Select
            className="accents"
            labelledBy={accentId}
            value={accent}
            onChange={onAccent}
            options={[
              { value: ANY_ACCENT, label: t("voices.anyAccent") },
              ...accents.map(({ code, label }) => ({ value: code, label })),
            ]}
          />
        </>
      )}
    </div>
  );
}
