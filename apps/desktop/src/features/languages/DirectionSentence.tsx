import { useTranslation } from "react-i18next";
import type { LanguagePair } from "../../ipc/types";
import { languageNameInSentence } from "../../lib/languages";
import type { LanguageRoles } from "./languageRoles";

interface DirectionSentenceProps {
  pair: LanguagePair | null;
  roles: Exclude<LanguageRoles, "pair">;
}

/**
 * What the languages chosen do, in plain words, for a mode that translates
 * one way; nothing until both are chosen and differ.
 */
export function DirectionSentence({ pair, roles }: DirectionSentenceProps) {
  const { t, i18n } = useTranslation();
  if (!pair || pair.mine === pair.theirs) return null;
  return (
    <p className="langs-phrase">
      {t(`languages.sentence.${roles}`, {
        mine: languageNameInSentence(pair.mine, i18n.language),
        theirs: languageNameInSentence(pair.theirs, i18n.language),
      })}
    </p>
  );
}
