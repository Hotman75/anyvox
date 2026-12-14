import { type CanvasHTMLAttributes, useRef } from "react";
import type { Direction } from "../../ipc/types";
import { useSoundTrace } from "./useSoundTrace";

interface SoundTraceProps extends Omit<CanvasHTMLAttributes<HTMLCanvasElement>, "children"> {
  /** Directions shown; several overlay in the same bands (the bubble). */
  directions: readonly Direction[];
  /** History shown, seconds. */
  seconds: number;
}

/**
 * Scrolling traces of the sound really sent to the translation service (top
 * band) and of the translation played (bottom band), per direction. Other
 * props go to the canvas (class, label, drag region…).
 */
export function SoundTrace({ directions, seconds, ...canvas }: SoundTraceProps) {
  const ref = useRef<HTMLCanvasElement>(null);
  useSoundTrace(ref, directions, seconds);
  return <canvas ref={ref} {...canvas} />;
}
