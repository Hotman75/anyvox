import { useCallback, useId } from "react";
import { useTranslation } from "react-i18next";
import type { Voice } from "../../ipc/types";
import { isNotListed } from "../../lib/voices";
import { Row } from "../settings/Row";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { VoiceListState } from "./useVoiceList";
import type { VoicePreview } from "./useVoicePreview";
import { VoicePicker } from "./VoicePicker";
import type { PersonSlot } from "./voiceSlot";

/** What every voice of the section shares. */
export interface VoiceTools {
  language: string | null;
  hasKey: boolean;
  list: VoiceListState;
  preview: VoicePreview;
  favorites: FavoriteVoices;
}

interface PersonVoiceRowProps extends VoiceTools {
  /** Counts from 0. */
  person: number;
  /** Voice in use, suggested or chosen. */
  voice: Voice;
  /** Chosen by the user rather than suggested. */
  own: boolean;
  onChoose: (name: string) => void;
  onSuggested: () => void;
}

/** Voice of one of the people heard, suggested until another is chosen. */
export function PersonVoiceRow({
  person,
  voice,
  own,
  language,
  hasKey,
  list,
  preview,
  favorites,
  onChoose,
  onSuggested,
}: PersonVoiceRowProps) {
  const { t } = useTranslation();
  const id = useId();
  const slot: PersonSlot = `person${person}`;
  const chosen = voice.kind === "prebuilt" ? voice.name : null;
  const notListed = chosen !== null && isNotListed(list.voices, chosen);
  const { stopOthers } = preview;
  const onStopOthers = useCallback(
    (kept: string | null) => stopOthers(slot, kept),
    [stopOthers, slot],
  );
  const hint = notListed
    ? t("voices.notListed", { voice: chosen })
    : own
      ? t("voices.people.own")
      : t("voices.people.suggested");
  return (
    <Row
      id={`${id}-person`}
      title={t("voices.people.person", { number: person + 1 })}
      hint={
        <>
          {hint}
          {own && (
            <>
              {" · "}
              <button type="button" className="lien" onClick={onSuggested}>
                {t("voices.people.reset")}
              </button>
            </>
          )}
        </>
      }
    >
      <VoicePicker
        labelledBy={`${id}-person`}
        voices={list.voices}
        language={language}
        chosen={chosen}
        favorites={favorites}
        disabled={!hasKey || list.error !== null}
        previewDisabled={!hasKey || notListed}
        phaseOf={(name) => preview.phaseOf(slot, name)}
        onPreview={(name) => preview.toggle(slot, name)}
        onStopOthers={onStopOthers}
        onChoose={onChoose}
      />
    </Row>
  );
}
