import { type RefObject, useEffect } from "react";
import { watchEnvelopes } from "../../ipc/envelopeWatch";
import type { Direction } from "../../ipc/types";
import { SoundTraceCanvas } from "./traceCanvas";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";
/** The animation stops this long after the last batch (nothing moves then). */
const ACTIVE_MS = 300;

/**
 * Draws the sound traces of `directions` (the last `seconds`) in `canvas`
 * while it is mounted: envelope batches are asked for only meanwhile.
 * Under reduced motion nothing animates: the trace is redrawn when a batch
 * arrives. Otherwise it scrolls smoothly while batches come, and stops
 * drawing shortly after they stop.
 */
export function useSoundTrace(
  canvas: RefObject<HTMLCanvasElement | null>,
  directions: readonly Direction[],
  seconds: number,
): void {
  // One string, so a new array with the same directions does not restart it.
  const shown = directions.join(",");

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const trace = new SoundTraceCanvas(element, shown.split(",") as Direction[], seconds);
    const calm = window.matchMedia(REDUCED_MOTION);
    const animate = typeof requestAnimationFrame === "function";
    let frame: number | null = null;
    let lastBatch = -Infinity;

    const tick = () => {
      frame = null;
      const now = performance.now();
      trace.draw(now, true);
      if (now - lastBatch < ACTIVE_MS) frame = requestAnimationFrame(tick);
    };
    const stopLoop = () => {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
    };
    const redraw = () => {
      if (calm.matches || !animate) trace.draw(performance.now(), false);
      else if (frame === null) frame = requestAnimationFrame(tick);
    };

    const stop = watchEnvelopes((direction, batch, restart) => {
      if (!trace.shows(direction)) return;
      lastBatch = performance.now();
      trace.feed(direction, batch, restart, lastBatch);
      redraw();
    });

    const remeasure = () => {
      trace.measure();
      // The loop may be stopped: draw once at the current position.
      if (calm.matches || !animate) trace.draw(performance.now(), false);
      else if (frame === null) trace.draw(performance.now(), true);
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
      window.removeEventListener("resize", remeasure);
      resized?.disconnect();
      themed.disconnect();
      calm.removeEventListener("change", motionChanged);
    };
  }, [canvas, shown, seconds]);
}
