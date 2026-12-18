import { useTranslation } from "react-i18next";
import { Icon } from "../../../components/ui/Icon";
import type { CallScope, Direction } from "../../../ipc/types";
import { languageName } from "../../../lib/languages";
import { LANGUAGE_ROLES, rolesOf } from "../../languages/languageRoles";
import { BubbleLanguageButton } from "../BubbleLanguageButton";
import type { BubbleLanguages, Side } from "../useBubbleLanguages";
import { CompactScope } from "./CompactScope";
import { pairBadges, shownWay } from "./compactPair";

interface CompactLanguagesProps {
  languages: BubbleLanguages;
  /** The one way the mode translates; `null` in a call. */
  direction: Direction | null;
  scope: CallScope;
  /** Windows can capture one application's sound (the other side of a call). */
  appCapture: boolean;
}

/**
 * The language heard, an arrow, the language produced. Each language opens
 * its menu; in a call, the arrow changes who is translated.
 */
export function CompactLanguages({
  languages,
  direction,
  scope,
  appCapture,
}: CompactLanguagesProps) {
  const { t, i18n } = useTranslation();
  const { current } = languages;
  const way = shownWay(direction, scope);
  const badges = pairBadges(current);
  const [from, to] = LANGUAGE_ROLES[rolesOf(way)].order;

  const button = (side: Side) => (
    <BubbleLanguageButton languages={languages} side={side} direction={direction}>
      {badges[side] ?? <span className="lb-inconnue">?</span>}
    </BubbleLanguageButton>
  );

  const label =
    way && current[from] && current[to]
      ? t("call.direction", {
          from: languageName(current[from], i18n.language),
          to: languageName(current[to], i18n.language),
        })
      : t("bubble.languages");

  return (
    <span className="lp" role="group" aria-label={label} data-tauri-drag-region>
      {button(from)}
      {direction ? (
        <span className="cf" aria-hidden="true" data-tauri-drag-region>
          <Icon name="arrow" />
        </span>
      ) : (
        <CompactScope scope={scope} appCapture={appCapture} />
      )}
      {button(to)}
    </span>
  );
}
