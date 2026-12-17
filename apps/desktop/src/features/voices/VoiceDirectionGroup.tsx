import { useCallback, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Segmented } from "../../components/ui/Segmented";
import type { Voice } from "../../ipc/types";
import { isNotListed } from "../../lib/voices";
import { Row } from "../settings/Row";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { VoiceListState } from "./useVoiceList";
import type { VoicePreview } from "./useVoicePreview";
import { VoicePicker } from "./VoicePicker";
import type { VoiceSlot } from "./voiceSlot";

type Kind = Voice["kind"];

interface VoiceDirectionGroupProps {
  slot: VoiceSlot;
  voice: Voice;
  /** Language the voice will speak; `null` before it is chosen. */
  language: string | null;
  hasKey: boolean;
  list: VoiceListState;
  preview: VoicePreview;
  /** Shared by every group. */
  favorites: FavoriteVoices;
  onChange: (voice: Voice) => void;
}

/**
 * Voice of one direction, or of the second person: the speaker's own, or one from the list. Asking
 * for a voice from the list saves nothing until one is picked. A saved
 * voice the list no longer has is told.
 */
export function VoiceDirectionGroup({
  slot,
  voice,
  language,
  hasKey,
  list,
  preview,
  favorites,
  onChange,
}: VoiceDirectionGroupProps) {
  const { t } = useTranslation();
  const id = useId();
  const [picking, setPicking] = useState(false);
  const kind: Kind = picking ? "prebuilt" : voice.kind;
  const chosen = voice.kind === "prebuilt" ? voice.name : null;
  const notListed = chosen !== null && isNotListed(list.voices, chosen);
  const { stopOthers } = preview;
  const onStopOthers = useCallback(
    (kept: string | null) => stopOthers(slot, kept),
    [stopOthers, slot],
  );

  const chooseKind = (next: Kind) => {
    setPicking(next === "prebuilt");
    if (next !== "reproduced") return;
    // At once: the listen buttons are about to go.
    onStopOthers(null);
    if (voice.kind !== "reproduced") onChange({ kind: "reproduced" });
  };

  return (
    <>
      <h2>{t(`voices.${slot}.heading`)}</h2>
      <div className="group">
        <Row
          id={`${id}-kind`}
          title={t(`voices.${slot}.title`)}
          hint={t(`voices.${slot}.hint`)}
          hintId={`${id}-hint`}
        >
          <Segmented
            role="radiogroup"
            className="deux voix-type"
            labelledBy={`${id}-kind`}
            describedBy={`${id}-hint`}
            value={kind}
            onChange={chooseKind}
            options={[
              { value: "reproduced", label: t(`voices.${slot}.own`), icon: "mic" },
              { value: "prebuilt", label: t("voices.fromList"), icon: "speaker" },
            ]}
          />
        </Row>
        {kind === "prebuilt" && (
          <Row id={`${id}-voice`} title={t("voices.chosen")} hint={t("voices.chosenHint")}>
            <VoicePicker
              labelledBy={`${id}-voice`}
              voices={list.voices}
              language={language}
              chosen={chosen}
              favorites={favorites}
              disabled={!hasKey || list.error !== null}
              previewDisabled={!hasKey || notListed}
              phaseOf={(name) => preview.phaseOf(slot, name)}
              onPreview={(name) => preview.toggle(slot, name)}
              onStopOthers={onStopOthers}
              onChoose={(name) => onChange({ kind: "prebuilt", name })}
            />
          </Row>
        )}
      </div>
      {notListed && (
        <Note tone="warn" role="status">
          <p>{t("voices.notListed", { voice: chosen })}</p>
        </Note>
      )}
    </>
  );
}
