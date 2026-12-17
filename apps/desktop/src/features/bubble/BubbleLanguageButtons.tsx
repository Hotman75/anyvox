import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Direction } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { LANGUAGE_ROLES, rolesOf } from "../languages/languageRoles";
import type { BubbleLanguages, Side } from "./useBubbleLanguages";

/** Id of the menu each button opens (see BubbleLanguagePanel). */
export const menuId = (side: Side) => `bulle-lang-${side}-list`;

interface BubbleLanguageButtonsProps {
  languages: BubbleLanguages;
  /**
   * The one way translated, shown by an arrow from the language heard to
   * the one produced; `null` in a call, where no arrow could tell "both".
   */
  direction: Direction | null;
}

/**
 * "My language → other language" of the bubble (the other one first when
 * listening, as in the main window; no arrow in a call): each language is a
 * button that opens the language menu under the bubble. Only the arrow, or
 * the gap in its place, and the room around move the bubble (buttons are no
 * drag region).
 */
export function BubbleLanguageButtons({ languages, direction }: BubbleLanguageButtonsProps) {
  const { t, i18n } = useTranslation();
  const { current, open } = languages;

  const { order, labels } = LANGUAGE_ROLES[rolesOf(direction)];

  const buttonText = (side: Side, code: string | undefined) => {
    if (direction) {
      const role = t(labels[side]);
      return code
        ? t("bubble.changeRole", { role, language: languageName(code, i18n.language) })
        : t("bubble.chooseRole", { role });
    }
    if (!code) return t(side === "mine" ? "bubble.chooseMine" : "bubble.chooseTheirs");
    const language = languageName(code, i18n.language);
    return side === "mine"
      ? t("bubble.changeMine", { language })
      : t("bubble.changeTheirs", { language });
  };

  const button = (side: Side) => {
    const code = current[side];
    const text = buttonText(side, code);
    return (
      <button
        ref={languages.buttonRef(side)}
        type="button"
        className="lb"
        aria-label={text}
        title={text}
        aria-haspopup="listbox"
        aria-expanded={open === side}
        aria-controls={open === side ? menuId(side) : undefined}
        onClick={() => languages.toggle(side)}
      >
        {code ? (
          <>
            <LanguageFlag code={code} />
            {languageBadge(code)}
          </>
        ) : (
          <Icon name="globe" className="lb-vide" />
        )}
      </button>
    );
  };

  const [from, to] = order;
  const label =
    direction && current[from] && current[to]
      ? t("call.direction", {
          from: languageName(current[from], i18n.language),
          to: languageName(current[to], i18n.language),
        })
      : t("bubble.languages");

  return (
    <span className="lp" role="group" aria-label={label} data-tauri-drag-region>
      {button(from)}
      <span className="lp-fl" aria-hidden="true" data-tauri-drag-region>
        {direction && <Icon name="arrow" />}
      </span>
      {button(to)}
    </span>
  );
}
