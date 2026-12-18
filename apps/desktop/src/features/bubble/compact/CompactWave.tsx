import { useRef } from "react";
import { useWaveLevel } from "./useWaveLevel";

/** Bars of the wave in a 22 × 18 drawing: left edge, and height at full sound. */
const BARS = [
  { x: 0.5, height: 8 },
  { x: 5, height: 13 },
  { x: 9.5, height: 18 },
  { x: 14, height: 13 },
  { x: 18.5, height: 8 },
];

/**
 * A wave of five bars, readable at this size where the glass threads are
 * not. `live`: it swells with the sound, heard or played; otherwise still.
 */
export function CompactWave({ live }: { live: boolean }) {
  const ref = useRef<SVGSVGElement>(null);
  useWaveLevel(ref, live);
  return (
    <svg ref={ref} className="co" viewBox="0 0 22 18" aria-hidden="true" focusable="false">
      {BARS.map(({ x, height }) => (
        <rect key={x} x={x} y={9 - height / 2} width="2.5" height={height} rx="1.25" />
      ))}
    </svg>
  );
}
