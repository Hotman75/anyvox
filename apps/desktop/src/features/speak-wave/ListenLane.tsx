import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Direction, LanguagePair } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { GlassThreads } from "../glass-threads/GlassThreads";
import { LanguageFlag } from "../languages/LanguageFlag";
import "./wave.css";

const INBOUND: readonly Direction[] = ["inbound"];

interface ListenLaneProps {
  pair: LanguagePair | null;
}

/**
 * "I listen" lane (inbound direction): glass threads moved by the call
 * application's sound and by the translation played, drawn outside React.
 * Goes inside the lanes group of `SpeakLane`.
 */
export function ListenLane({ pair }: ListenLaneProps) {
  const { t, i18n } = useTranslation();
  const direction = pair
    ? t("call.direction", {
        from: languageName(pair.theirs, i18n.language),
        to: languageName(pair.mine, i18n.language),
      })
    : undefined;

  return (
    <div className="lane ecoute">
      <span className="lane-l">
        <Icon name="head" />
        {t("call.iListen")}
      </span>
      <GlassThreads directions={INBOUND} aria-hidden="true" title={t("call.traceLegend")} />
      {pair && (
        <span className="lane-d">
          {/* Same order as "I speak" (mine first), the arrow turned back. */}
          <span aria-hidden="true" className="lane-d-badges">
            <LanguageFlag code={pair.mine} />{languageBadge(pair.mine)}
            <Icon name="arrow" className="retour" />
            <LanguageFlag code={pair.theirs} />{languageBadge(pair.theirs)}
          </span>
          <span className="sr-only-text">{direction}</span>
        </span>
      )}
    </div>
  );
}
