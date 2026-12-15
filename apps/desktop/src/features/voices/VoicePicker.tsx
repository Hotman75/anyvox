import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { useDismiss } from "../../components/ui/useDismiss";
import type { VoiceInfo } from "../../ipc/voices";
import { chosenLabel } from "../../lib/voices";
import { PreviewButton } from "./PreviewButton";
import { VoiceMenu } from "./VoiceMenu";

interface VoicePickerProps {
  labelledBy: string;
  /** `null` while loading, or when the list cannot be had. */
  voices: VoiceInfo[] | null;
  /** Name of the chosen voice; `null` before the first choice. */
  chosen: string | null;
  /** The list cannot be opened (the section tells why). */
  disabled: boolean;
  /** Listening is impossible (no key). */
  previewDisabled: boolean;
  isPlaying: (voice: string) => boolean;
  onPreview: (voice: string) => void;
  onChoose: (voice: string) => void;
}

/**
 * The chosen voice, with its list and a button to listen to it. The list
 * is open at once when no voice is chosen yet.
 */
export function VoicePicker({
  labelledBy,
  voices,
  chosen,
  disabled,
  previewDisabled,
  isPlaying,
  onPreview,
  onChoose,
}: VoicePickerProps) {
  const { t } = useTranslation();
  const [wanted, setWanted] = useState(chosen === null);
  const open = wanted && !disabled;
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const valueId = useId();

  const close = () => {
    setWanted(false);
    button.current?.focus();
  };
  useDismiss(
    open,
    (target) => root.current?.contains(target) ?? false,
    (reason) => (reason === "escape" ? close() : setWanted(false)),
  );

  return (
    <div className="voix-choisie" ref={root}>
      <button
        ref={button}
        type="button"
        className={open ? "sel sm open" : "sel sm"}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-labelledby={`${labelledBy} ${valueId}`}
        disabled={disabled}
        onClick={() => setWanted(!open)}
      >
        <Icon name="speaker" />
        <span id={valueId} className={chosen === null ? "placeholder" : undefined}>
          {chosen === null ? t("voices.choose") : chosenLabel(voices, chosen)}
        </span>
        <Icon name="chev" />
      </button>
      {chosen !== null && (
        <PreviewButton
          className="grand"
          label={chosenLabel(voices, chosen)}
          playing={isPlaying(chosen)}
          disabled={previewDisabled}
          onToggle={() => onPreview(chosen)}
        />
      )}
      {open && (
        <VoiceMenu
          id={menuId}
          label={t("voices.list")}
          voices={voices}
          selected={chosen}
          isPlaying={isPlaying}
          onPreview={onPreview}
          onChoose={(voice) => {
            close();
            if (voice !== chosen) onChoose(voice);
          }}
        />
      )}
    </div>
  );
}
