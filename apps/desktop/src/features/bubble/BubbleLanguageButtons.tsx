import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import type { BubbleLanguages, Side } from "./useBubbleLanguages";

/** Id of the menu each button opens (see BubbleLanguagePanel). */
export const menuId = (side: Side) => `bulle-lang-${side}-list`;

interface BubbleLanguageButtonsProps {
  languages: BubbleLanguages;
  /** Only the other person is translated (Listen): the arrow points to my language. */
  incoming?: boolean;
}

/**
 * "My language → other language" of the bubble (← when listening): each language is a button
 * that opens the language menu under the bubble. Only the arrow and the gap
 * around move the bubble (buttons are no drag region).
 */
export function BubbleLanguageButtons({ languages, incoming = false }: BubbleLanguageButtonsProps) {
  const { t, i18n } = useTranslation();
  const { current, open } = languages;

  const label = (side: Side, code: string | undefined) => {
    if (!code) return t(side === "mine" ? "bubble.chooseMine" : "bubble.chooseTheirs");
    const language = languageName(code, i18n.language);
    return side === "mine"
      ? t("bubble.changeMine", { language })
      : t("bubble.changeTheirs", { language });
  };

  const button = (side: Side) => {
    const code = current[side];
    const text = label(side, code);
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

  const direction =
    current.mine && current.theirs
      ? t("call.direction", {
          from: languageName(incoming ? current.theirs : current.mine, i18n.language),
          to: languageName(incoming ? current.mine : current.theirs, i18n.language),
        })
      : t("bubble.languages");

  return (
    <span className="lp" role="group" aria-label={direction} data-tauri-drag-region>
      {button("mine")}
      <span className="lp-fl" aria-hidden="true" data-tauri-drag-region>
        <Icon name="arrow" className={incoming ? "retour" : undefined} />
      </span>
      {button("theirs")}
    </span>
  );
}
