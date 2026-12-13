import { type ReactNode, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { LanguagePair, OutputRoute } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { useGlassWave } from "./useGlassWave";
import type { WaveVariant } from "./wave";
import "./wave.css";

const SPEAK: readonly WaveVariant[] = ["speak"];

interface SpeakLaneProps {
  pair: LanguagePair | null;
  output: OutputRoute;
  /** Other lanes of the group ("I listen"). */
  children?: ReactNode;
}

/**
 * "I speak" lane: a glass wave fed by the real microphone levels, drawn
 * outside React. Level frames are only sent while this lane is shown.
 */
export function SpeakLane({ pair, output, children }: SpeakLaneProps) {
  const { t, i18n } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);

  useGlassWave(canvas, "lane", SPEAK);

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
        <canvas ref={canvas} aria-hidden="true" />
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
