import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { onLevels } from "../../ipc/events";
import type { LanguagePair, OutputRoute } from "../../ipc/types";
import { setLevelsSubscribed } from "../../ipc/window";
import { languageBadge, languageName } from "../../lib/languages";
import { SpeakWave } from "./wave";
import "./wave.css";

interface SpeakLaneProps {
  pair: LanguagePair | null;
  output: OutputRoute;
}

/**
 * "I speak" lane: a wave fed by the real microphone levels, drawn outside
 * React. Level frames are only sent while this lane is shown.
 */
export function SpeakLane({ pair, output }: SpeakLaneProps) {
  const { t, i18n } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const wave = new SpeakWave(element);
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
    const start = performance.now();
    const now = () => (performance.now() - start) / 1000;
    let frame = 0;
    const loop = () => {
      wave.draw(now());
      if (!calm.matches) frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);

    let stopped = false;
    let unlisten: (() => void) | null = null;
    onLevels((levels) => {
      wave.feed(levels.outbound.inputPeak, now());
      if (calm.matches) wave.draw(now());
    }).then(
      (stop) => {
        if (stopped) stop();
        else unlisten = stop;
      },
      () => {
        // No level channel: the wave stays flat.
      },
    );
    void setLevelsSubscribed(true).catch(() => {});

    const resize = () => {
      wave.measure();
      // Without animation nothing redraws on its own.
      if (calm.matches) wave.draw(now());
    };
    window.addEventListener("resize", resize);
    // Theme switch: colours come from CSS variables.
    const observer = new MutationObserver(resize);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    const onCalm = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(loop);
    };
    calm.addEventListener("change", onCalm);

    return () => {
      stopped = true;
      unlisten?.();
      void setLevelsSubscribed(false).catch(() => {});
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      observer.disconnect();
      calm.removeEventListener("change", onCalm);
    };
  }, []);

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
              {languageBadge(pair.mine)}
              <Icon name="arrow" />
              {languageBadge(pair.theirs)}
            </span>
            <span className="sr-only-text">{direction}</span>
          </span>
        )}
      </div>
    </div>
  );
}
