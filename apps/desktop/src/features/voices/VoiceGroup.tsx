import { useCallback, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Segmented } from "../../components/ui/Segmented";
import type { Direction, Voice } from "../../ipc/types";
import { isNotListed } from "../../lib/voices";
import { Row } from "../settings/Row";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { VoiceListState } from "./useVoiceList";
import type { VoicePreview } from "./useVoicePreview";
import { VoicePicker } from "./VoicePicker";

type Kind = Voice["kind"];

interface VoiceGroupProps {
  /** Whose translation the voice says: the user's, or what they hear. */
  direction: Direction;
  voice: Voice;
  /** Language the voice will speak; `null` before it is chosen. */
  language: string | null;
  hasKey: boolean;
  list: VoiceListState;
  preview: VoicePreview;
  favorites: FavoriteVoices;
  onChange: (voice: Voice) => void;
}

/**
 * The voice of one direction's translation: the speaker's own, or one from
 * the list. Asking for a voice from the list saves nothing until one is
 * picked. A saved voice the list no longer has is told.
 */
export function VoiceGroup({
  direction,
  voice,
  language,
  hasKey,
  list,
  preview,
  favorites,
  onChange,
}: VoiceGroupProps) {
  const { t } = useTranslation();
  const id = useId();
  const [picking, setPicking] = useState(false);
  const kind: Kind = picking ? "prebuilt" : voice.kind;
  const chosen = voice.kind === "prebuilt" ? voice.name : null;
  const notListed = chosen !== null && isNotListed(list.voices, chosen);
  const { stopOthers, phaseOf, toggle } = preview;
  const onStopOthers = useCallback(
    (kept: string | null) => stopOthers(direction, kept),
    [stopOthers, direction],
  );
  const phaseOfVoice = useCallback((name: string) => phaseOf(direction, name), [phaseOf, direction]);
  const onPreview = useCallback((name: string) => toggle(direction, name), [toggle, direction]);

  const chooseKind = (next: Kind) => {
    setPicking(next === "prebuilt");
    if (next !== "reproduced") return;
    // At once: the listen buttons are about to go.
    onStopOthers(null);
    if (voice.kind !== "reproduced") onChange({ kind: "reproduced" });
  };

  return (
    <>
      <h2>{t(`voices.${direction}.heading`)}</h2>
      <div className="group">
        <Row
          id={`${id}-kind`}
          title={t(`voices.${direction}.title`)}
          hint={t(`voices.${direction}.hint`)}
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
              { value: "reproduced", label: t(`voices.${direction}.own`), icon: "mic" },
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
              phaseOf={phaseOfVoice}
              onPreview={onPreview}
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
