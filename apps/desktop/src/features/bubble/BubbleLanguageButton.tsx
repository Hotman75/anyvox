import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Direction } from "../../ipc/types";
import { languageName } from "../../lib/languages";
import { LANGUAGE_ROLES, rolesOf } from "../languages/languageRoles";
import type { BubbleLanguages, Side } from "./useBubbleLanguages";

/** Id of the menu each button opens (see BubbleLanguagePanel). */
export const menuId = (side: Side) => `bulle-lang-${side}-list`;

interface BubbleLanguageButtonProps {
  languages: BubbleLanguages;
  side: Side;
  /** The one way the mode translates; `null` in a call ("my language", "the other"). */
  direction: Direction | null;
  /** What the button shows: the language, or that none is chosen. */
  children: ReactNode;
}

/** One language of the bubble: a button that opens the language menu by it. */
export function BubbleLanguageButton({
  languages,
  side,
  direction,
  children,
}: BubbleLanguageButtonProps) {
  const { t, i18n } = useTranslation();
  const open = languages.open === side;
  const code = languages.current[side];
  const language = code && languageName(code, i18n.language);

  const label = () => {
    if (direction) {
      const role = t(LANGUAGE_ROLES[rolesOf(direction)].labels[side]);
      return language
        ? t("bubble.changeRole", { role, language })
        : t("bubble.chooseRole", { role });
    }
    if (!language) return t(side === "mine" ? "bubble.chooseMine" : "bubble.chooseTheirs");
    return t(side === "mine" ? "bubble.changeMine" : "bubble.changeTheirs", { language });
  };
  const text = label();

  return (
    <button
      ref={languages.buttonRef(side)}
      type="button"
      className="lb"
      aria-label={text}
      title={text}
      aria-haspopup="listbox"
      aria-expanded={open}
      aria-controls={open ? menuId(side) : undefined}
      onClick={() => languages.toggle(side)}
    >
      {children}
    </button>
  );
}
