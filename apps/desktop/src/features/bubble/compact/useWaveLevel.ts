import { type RefObject, useEffect } from "react";
import { watchEnvelopes } from "../../../ipc/envelopeWatch";
import type { Direction } from "../../../ipc/types";
import { recentHeight, ThreadLevel } from "../../glass-threads/threadLevel";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";
/** Without a batch for this long, the sound is over, ms. */
const SILENT_MS = 300;
/** Longest step of the level, ms (after a pause of the animation). */
const MAX_STEP_MS = 100;

/**
 * Sets `--niveau` (0..1) on `element` to the loudest sound heard or played
 * in either direction, while `live`. Sound frames are asked for only
 * meanwhile, and the animation runs only while there is sound. Under reduced
 * motion the bars keep still.
 */
export function useWaveLevel(element: RefObject<SVGSVGElement | null>, live: boolean): void {
  useEffect(() => {
    const svg = element.current;
    if (!svg || !live || window.matchMedia?.(REDUCED_MOTION).matches) return;
    const level = new ThreadLevel();
    const heights: Record<Direction, number> = { inbound: 0, outbound: 0 };
    let frame: number | null = null;
    let last = 0;
    // One per direction: a direction that closes sends nothing more, while
    // the other goes on.
    const silent: Partial<Record<Direction, ReturnType<typeof setTimeout>>> = {};

    const tick = (now: number) => {
      level.advance(Math.min(MAX_STEP_MS, Math.max(0, now - last)));
      last = now;
      svg.style.setProperty("--niveau", level.value.toFixed(3));
      frame = level.value === 0 && level.target === 0 ? null : requestAnimationFrame(tick);
    };
    const aim = (target: number) => {
      level.target = target;
      if (frame !== null || (target === 0 && level.value === 0)) return;
      last = performance.now();
      frame = requestAnimationFrame(tick);
    };

    const stop = watchEnvelopes((direction, batch) => {
      heights[direction] = Math.max(recentHeight(batch.captured), recentHeight(batch.played));
      aim(Math.max(heights.inbound, heights.outbound));
      clearTimeout(silent[direction]);
      silent[direction] = setTimeout(() => {
        heights[direction] = 0;
        aim(Math.max(heights.inbound, heights.outbound));
      }, SILENT_MS);
    });

    return () => {
      stop();
      clearTimeout(silent.inbound);
      clearTimeout(silent.outbound);
      if (frame !== null) cancelAnimationFrame(frame);
      svg.style.removeProperty("--niveau");
    };
  }, [element, live]);
}
