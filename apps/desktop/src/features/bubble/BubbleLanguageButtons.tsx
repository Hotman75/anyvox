import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Direction } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { LANGUAGE_ROLES, rolesOf } from "../languages/languageRoles";
import { BubbleLanguageButton } from "./BubbleLanguageButton";
import type { BubbleLanguages, Side } from "./useBubbleLanguages";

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
  const { current } = languages;

  const button = (side: Side) => {
    const code = current[side];
    return (
      <BubbleLanguageButton languages={languages} side={side} direction={direction}>
        {code ? (
          <>
            <LanguageFlag code={code} />
            {languageBadge(code)}
          </>
        ) : (
          <Icon name="globe" className="lb-vide" />
        )}
      </BubbleLanguageButton>
    );
  };

  const [from, to] = LANGUAGE_ROLES[rolesOf(direction)].order;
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
