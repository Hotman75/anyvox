import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Direction, LanguagePair } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { SoundTrace } from "../sound-trace/SoundTrace";
import "./wave.css";

const INBOUND: readonly Direction[] = ["inbound"];
/** History shown in a lane, seconds. */
const LANE_SECONDS = 6;

interface ListenLaneProps {
  pair: LanguagePair | null;
}

/**
 * "I listen" lane (inbound direction): traces of the call application's
 * sound sent to the translation and of the translation played, drawn
 * outside React.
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
      <SoundTrace
        directions={INBOUND}
        seconds={LANE_SECONDS}
        aria-hidden="true"
        title={t("call.traceLegend")}
      />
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
