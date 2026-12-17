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
  /** Shown without "I speak": reads as the languages above, heard first. */
  alone?: boolean;
}

/**
 * "I listen" lane (inbound direction): glass threads moved by the call
 * application's sound and by the translation played, drawn outside React.
 * Goes inside the lanes group of `SpeakLane`.
 */
export function ListenLane({ pair, alone = false }: ListenLaneProps) {
  const { t, i18n } = useTranslation();
  const direction = pair
    ? t("call.direction", {
        from: languageName(pair.theirs, i18n.language),
        to: languageName(pair.mine, i18n.language),
      })
    : undefined;

  const [first, second] = alone ? [pair?.theirs, pair?.mine] : [pair?.mine, pair?.theirs];

  return (
    <div className="lane ecoute">
      <span className="lane-l">
        <span className="lane-i"><Icon name="head" /></span>
        {t("call.iListen")}
      </span>
      <GlassThreads directions={INBOUND} aria-hidden="true" title={t("call.traceLegend")} />
      {first && second && (
        <span className="lane-d">
          {/* Next to "I speak": same order (mine first), the arrow turned back. */}
          <span aria-hidden="true" className="lane-d-badges">
            <LanguageFlag code={first} />{languageBadge(first)}
            <Icon name="arrow" className={alone ? undefined : "retour"} />
            <LanguageFlag code={second} />{languageBadge(second)}
          </span>
          <span className="sr-only-text">{direction}</span>
        </span>
      )}
    </div>
  );
}
