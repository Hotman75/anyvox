import { type RefObject, useEffect } from "react";
import { watchLevels } from "../../ipc/levelsWatch";
import { peakFor } from "./levelSource";
import { GlassWave, type WaveSize, type WaveVariant } from "./wave";
import { WaveLoop } from "./waveLoop";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

/**
 * Draws a glass wave in `canvas` while it is mounted: level frames are
 * asked for only meanwhile. Under reduced motion nothing animates on its
 * own: the wave is redrawn when a frame arrives. Otherwise the animation
 * slows down after a few seconds without any level, and speeds up again at
 * the next one (see `WaveLoop`).
 */
export function useGlassWave(
  canvas: RefObject<HTMLCanvasElement | null>,
  size: WaveSize,
  variants: readonly WaveVariant[],
): void {
  // One string, so a new array with the same voices does not restart it.
  const voices = variants.join(",");

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const shown = voices.split(",") as WaveVariant[];
    const wave = new GlassWave(element, { size, variants: shown });
    const calm = window.matchMedia(REDUCED_MOTION);
    const start = performance.now();
    const now = () => (performance.now() - start) / 1000;

    const loop = new WaveLoop(() => wave.frame(now(), false));
    const restart = () => {
      loop.stop();
      if (calm.matches) wave.frame(now(), true);
      else loop.start();
    };
    restart();

    const stop = watchLevels((levels) => {
      let sound = false;
      for (const variant of shown) {
        const peak = peakFor(levels, variant);
        wave.feed(variant, peak);
        if (peak > 0) sound = true;
      }
      if (calm.matches) wave.frame(now(), true);
      else loop.levels(sound);
    });

    const redraw = () => {
      wave.measure();
      // Without animation nothing redraws on its own.
      if (calm.matches) wave.frame(now(), true);
    };
    window.addEventListener("resize", redraw);
    const resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(redraw);
    resized?.observe(element);
    // Theme switch: colours come from CSS variables.
    const themed = new MutationObserver(redraw);
    themed.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    calm.addEventListener("change", restart);

    return () => {
      stop();
      loop.stop();
      window.removeEventListener("resize", redraw);
      resized?.disconnect();
      themed.disconnect();
      calm.removeEventListener("change", restart);
    };
  }, [canvas, size, voices]);
}
