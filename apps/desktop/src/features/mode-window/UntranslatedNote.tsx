import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { LanguagePair } from "../../ipc/types";
import { languageNameInSentence } from "../../lib/languages";
import type { UntranslatedView } from "../../lib/untranslated";

interface UntranslatedNoteProps {
  view: UntranslatedView;
  /** Translates the other way round from now on. */
  onSwap: (pair: LanguagePair) => void;
  onDismiss: () => void;
}

/**
 * Translating, but nothing comes back: the voice seems to be in the
 * language translated into already. Offers the languages the other way
 * round, saying what that gives.
 */
export function UntranslatedNote({ view, onSwap, onDismiss }: UntranslatedNoteProps) {
  const { t, i18n } = useTranslation();
  const named = (code: string) => languageNameInSentence(code, i18n.language);
  const { ways, swapped } = view;
  // One way to show the swapped pair: the one that goes untranslated.
  const incoming = ways[0]?.direction === "inbound";

  return (
    <Note tone="warn" className="untranslated" role="status" onDismiss={onDismiss}>
      {ways.map(({ direction, language }) => (
        <p key={direction}>{t(`untranslated.${direction}`, { language: named(language) })}</p>
      ))}
      {swapped && (
        <button type="button" className="lien" onClick={() => onSwap(swapped)}>
          {t("untranslated.swap", {
            from: named(incoming ? swapped.theirs : swapped.mine),
            to: named(incoming ? swapped.mine : swapped.theirs),
          })}
        </button>
      )}
    </Note>
  );
}
