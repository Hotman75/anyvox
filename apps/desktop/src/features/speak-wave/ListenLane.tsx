import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { LanguagePair } from "../../ipc/types";
import { languageBadge, languageName } from "../../lib/languages";
import { LanguageFlag } from "../languages/LanguageFlag";
import { useGlassWave } from "./useGlassWave";
import type { WaveVariant } from "./wave";
import "./wave.css";

const LISTEN: readonly WaveVariant[] = ["listen"];

interface ListenLaneProps {
  pair: LanguagePair | null;
}

/**
 * "I listen" lane (inbound direction): a glass wave fed by the call
 * application's sound and by the translation played, drawn outside React.
 * Goes inside the lanes group of `SpeakLane`.
 */
export function ListenLane({ pair }: ListenLaneProps) {
  const { t, i18n } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);

  useGlassWave(canvas, "lane", LISTEN);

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
      <canvas ref={canvas} aria-hidden="true" />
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
