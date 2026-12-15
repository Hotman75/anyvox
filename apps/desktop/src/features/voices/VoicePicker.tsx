import { type FocusEvent, useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { useDismiss } from "../../components/ui/useDismiss";
import type { VoiceInfo } from "../../ipc/voices";
import { chosenLabel } from "../../lib/voices";
import { PreviewButton } from "./PreviewButton";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { PreviewPhase } from "./useVoicePreview";
import { VoiceMenu } from "./VoiceMenu";

interface VoicePickerProps {
  labelledBy: string;
  /** `null` while loading, or when the list cannot be had. */
  voices: VoiceInfo[] | null;
  /** Language the voice will speak; `null` before it is chosen. */
  language: string | null;
  /** Name of the chosen voice; `null` before the first choice. */
  chosen: string | null;
  favorites: FavoriteVoices;
  /** The list cannot be opened (the section tells why). */
  disabled: boolean;
  /** Listening is impossible (no key). */
  previewDisabled: boolean;
  phaseOf: (voice: string) => PreviewPhase | null;
  onPreview: (voice: string) => void;
  /**
   * Only the voice `kept`, if any, still has its button on screen: any
   * other one must stop. Must be stable between renders.
   */
  onStopOthers: (kept: string | null) => void;
  onChoose: (voice: string) => void;
}

/**
 * The chosen voice, with its list and a button to listen to it. The list
 * is open at once, without taking the focus, when no voice is chosen yet.
 */
export function VoicePicker({
  labelledBy,
  voices,
  language,
  chosen,
  favorites,
  disabled,
  previewDisabled,
  phaseOf,
  onPreview,
  onStopOthers,
  onChoose,
}: VoicePickerProps) {
  const { t } = useTranslation();
  const [wanted, setWanted] = useState(chosen === null);
  const [byButton, setByButton] = useState(false);
  // Voice just picked, until the settings say so.
  const [picked, setPicked] = useState<string | null>(null);
  const open = wanted && !disabled;
  const linesShown = open && voices !== null;
  const kept = picked ?? chosen;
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

  useEffect(() => {
    if (!linesShown) onStopOthers(kept);
  }, [linesShown, kept, onStopOthers]);
  useEffect(() => () => onStopOthers(null), [onStopOthers]);
  const onHidden = useCallback(() => onStopOthers(chosen), [chosen, onStopOthers]);

  const toggleList = () => {
    setWanted(!open);
    setByButton(true);
    setPicked(null);
  };
  // The focus went elsewhere by itself: it stays there.
  const onBlur = (e: FocusEvent) => {
    if (e.relatedTarget && !root.current?.contains(e.relatedTarget)) setWanted(false);
  };
  const chosenPhase = chosen === null ? null : phaseOf(chosen);

  return (
    <div className="voix-choisie" ref={root} onBlur={onBlur}>
      <button
        ref={button}
        type="button"
        className={open ? "sel sm open" : "sel sm"}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-labelledby={`${labelledBy} ${valueId}`}
        disabled={disabled}
        onClick={toggleList}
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
          phase={chosenPhase}
          disabled={previewDisabled && chosenPhase === null}
          onToggle={() => onPreview(chosen)}
        />
      )}
      {open && (
        <VoiceMenu
          id={menuId}
          label={t("voices.list")}
          voices={voices}
          language={language}
          selected={chosen}
          favorites={favorites}
          takeFocus={byButton}
          phaseOf={phaseOf}
          onPreview={onPreview}
          onHidden={onHidden}
          onChoose={(voice) => {
            close();
            setPicked(voice);
            if (voice !== chosen) onChoose(voice);
          }}
        />
      )}
    </div>
  );
}
