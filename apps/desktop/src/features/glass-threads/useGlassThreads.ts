import { type RefObject, useEffect } from "react";
import { watchEnvelopes } from "../../ipc/envelopeWatch";
import type { Direction } from "../../ipc/types";
import { ThreadCanvas } from "./threadCanvas";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";
/** Without a batch for this long, the sound is over, ms. */
const SILENT_MS = 300;

/**
 * Draws the glass threads of `directions` in `canvas` while it is mounted:
 * sound frames are asked for only meanwhile. The animation runs only while
 * there is sound to show. Under reduced motion nothing sways: the threads
 * are redrawn when a batch arrives.
 */
export function useGlassThreads(
  canvas: RefObject<HTMLCanvasElement | null>,
  directions: readonly Direction[],
): void {
  // One string, so a new array with the same directions does not restart it.
  const shown = directions.join(",");

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const threads = new ThreadCanvas(element, shown.split(",") as Direction[]);
    const calm = window.matchMedia(REDUCED_MOTION);
    const animated = () => !calm.matches && typeof requestAnimationFrame === "function";
    let frame: number | null = null;
    let silent: ReturnType<typeof setTimeout> | undefined;

    const tick = () => {
      frame = null;
      threads.draw(performance.now(), true);
      if (!threads.resting) frame = requestAnimationFrame(tick);
    };
    const stopLoop = () => {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
    };
    const redraw = () => {
      if (!animated()) threads.draw(performance.now(), false);
      else if (frame === null && !threads.resting) frame = requestAnimationFrame(tick);
    };

    const stop = watchEnvelopes((direction, batch) => {
      if (!threads.shows(direction)) return;
      threads.feed(direction, batch);
      clearTimeout(silent);
      silent = setTimeout(() => {
        threads.silence();
        redraw();
      }, SILENT_MS);
      redraw();
    });

    const remeasure = () => {
      threads.measure();
      // Resizing clears the canvas, and the loop may be stopped.
      if (frame === null) threads.draw(performance.now(), animated());
    };
    const motionChanged = () => {
      stopLoop();
      redraw();
    };
    window.addEventListener("resize", remeasure);
    const resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(remeasure);
    resized?.observe(element);
    // Theme switch: colours come from CSS variables.
    const themed = new MutationObserver(remeasure);
    themed.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    calm.addEventListener("change", motionChanged);
    remeasure();

    return () => {
      stop();
      stopLoop();
      clearTimeout(silent);
      window.removeEventListener("resize", remeasure);
      resized?.disconnect();
      themed.disconnect();
      calm.removeEventListener("change", motionChanged);
    };
  }, [canvas, shown]);
}
