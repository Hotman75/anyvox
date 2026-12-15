import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import type { Direction, Voice } from "../../ipc/types";
import { Row } from "../settings/Row";
import type { VoiceListState } from "./useVoiceList";
import type { VoicePreview } from "./useVoicePreview";
import { VoicePicker } from "./VoicePicker";

type Kind = Voice["kind"];

interface VoiceDirectionGroupProps {
  direction: Direction;
  voice: Voice;
  hasKey: boolean;
  list: VoiceListState;
  preview: VoicePreview;
  onChange: (voice: Voice) => void;
}

/**
 * Voice of one direction: the speaker's own, or one from the list. Asking
 * for a voice from the list saves nothing until one is picked.
 */
export function VoiceDirectionGroup({
  direction,
  voice,
  hasKey,
  list,
  preview,
  onChange,
}: VoiceDirectionGroupProps) {
  const { t } = useTranslation();
  const id = useId();
  const [picking, setPicking] = useState(false);
  const kind: Kind = picking ? "prebuilt" : voice.kind;

  const chooseKind = (next: Kind) => {
    setPicking(next === "prebuilt");
    if (next === "reproduced" && voice.kind !== "reproduced") onChange({ kind: "reproduced" });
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
              chosen={voice.kind === "prebuilt" ? voice.name : null}
              disabled={!hasKey || list.error !== null}
              previewDisabled={!hasKey}
              isPlaying={(name) => preview.isPlaying(direction, name)}
              onPreview={(name) => preview.toggle(direction, name)}
              onChoose={(name) => onChange({ kind: "prebuilt", name })}
            />
          </Row>
        )}
      </div>
    </>
  );
}
