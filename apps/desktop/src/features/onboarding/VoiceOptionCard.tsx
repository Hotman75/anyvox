import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { IconName } from "../../components/ui/icons";
import type { VoiceOption } from "../../ipc/types";
import { megabytes, type VoiceOptionView } from "../settings/voiceOption";

const ICON: Record<VoiceOption, IconName> = {
  voicePerPerson: "people",
  separateVoices: "overlap",
};

interface VoiceOptionCardProps {
  view: VoiceOptionView;
  /** How many people can have their own voice. */
  people: number;
  checked: boolean;
  /** Already turned on. */
  active: boolean;
  disabled: boolean;
  onPick: () => void;
}

/** One option to choose: what it brings, then its cost and size. */
export function VoiceOptionCard({
  view: { option, bytes },
  people,
  checked,
  active,
  disabled,
  onPick,
}: VoiceOptionCardProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <label className="carte-voix">
      <input
        type="radio"
        name="voice-option"
        className="sr-only-text"
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-text`}
        checked={checked}
        disabled={disabled}
        onChange={onPick}
      />
      <span className="ico">
        <Icon name={ICON[option]} />
      </span>
      <span className="tx" id={`${id}-text`}>
        <b id={`${id}-title`}>{t(`voiceOptions.${option}.title`)}</b>
        <span>{t(`voiceOptions.${option}.short`)}</span>
        <small>
          {[
            t(`voiceOptions.${option}.limits`, { people }),
            bytes !== null && t("voiceOptions.size", { size: megabytes(bytes) }),
            active && t("voiceOptions.active"),
          ]
            .filter(Boolean)
            .join(" · ")}
        </small>
      </span>
      <i className="rond" aria-hidden="true" />
    </label>
  );
}
