import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { Direction, LanguagePair, OutputRoute } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { SoundTrace } from "../sound-trace/SoundTrace";
import "./wave.css";

const OUTBOUND: readonly Direction[] = ["outbound"];
/** History shown in a lane, seconds. */
const LANE_SECONDS = 6;

interface SpeakLaneProps {
  pair: LanguagePair | null;
  output: OutputRoute;
  /** Other lanes of the group ("I listen"). */
  children?: ReactNode;
}

/**
 * "I speak" lane: traces of the sound sent to the translation and of the
 * translation played, drawn outside React. Sound frames are only sent while
 * this lane is shown.
 */
export function SpeakLane({ pair, output, children }: SpeakLaneProps) {
  const { t, i18n } = useTranslation();
  const direction = pair
    ? t("call.direction", {
        from: languageName(pair.mine, i18n.language),
        to: languageName(pair.theirs, i18n.language),
      })
    : undefined;

  return (
    <div className="lanes" role="group" aria-label={t("call.activity")}>
      <div className="lane parle" title={t(`outputs.${output}`)}>
        <span className="lane-l">
          <Icon name="mic" />
          {t("call.iSpeak")}
        </span>
        <SoundTrace
          directions={OUTBOUND}
          seconds={LANE_SECONDS}
          aria-hidden="true"
          title={t("call.traceLegend")}
        />
        {pair && (
          <span className="lane-d">
            <span aria-hidden="true" className="lane-d-badges">
              <LanguageFlag code={pair.mine} />{languageBadge(pair.mine)}
              <Icon name="arrow" />
              <LanguageFlag code={pair.theirs} />{languageBadge(pair.theirs)}
            </span>
            <span className="sr-only-text">{direction}</span>
          </span>
        )}
      </div>
      {children}
    </div>
  );
}
