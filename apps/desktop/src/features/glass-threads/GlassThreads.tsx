import { type CanvasHTMLAttributes, useRef } from "react";
import type { Direction } from "../../ipc/types";
import { useGlassThreads } from "./useGlassThreads";

interface GlassThreadsProps extends Omit<CanvasHTMLAttributes<HTMLCanvasElement>, "children"> {
  /** Directions shown, the first behind. */
  directions: readonly Direction[];
}

/**
 * Glass threads that swell with the sound, in place: clear ones behind for
 * the sound heard, coloured ones in front for the translation played. Other
 * props go to the canvas (class, label, drag region…).
 */
export function GlassThreads({ directions, ...canvas }: GlassThreadsProps) {
  const ref = useRef<HTMLCanvasElement>(null);
  useGlassThreads(ref, directions);
  return <canvas ref={ref} {...canvas} />;
}
