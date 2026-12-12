import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useGlassWave } from "../speak-wave/useGlassWave";
import type { WaveVariant } from "../speak-wave/wave";

const VOICES: readonly WaveVariant[] = ["speak", "listen"];

/**
 * The bubble's mini wave ("I speak" thread, "I listen" ribbon). Level
 * frames are asked for only while it is shown.
 */
export function BubbleWave() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  useGlassWave(canvas, "pill", VOICES);
  return (
    <canvas
      ref={canvas}
      className="bulle-onde"
      role="img"
      aria-label={t("bubble.activity")}
      data-tauri-drag-region
    />
  );
}
