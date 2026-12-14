import { type CSSProperties, useEffect, useState } from "react";

interface SliderProps {
  /** Value saved by the engine. */
  value: number;
  /** Called once a move ends (pointer released, key released, focus lost). */
  onCommit: (value: number) => void;
  labelledBy: string;
  /** Text read out for a value (for example "80 %"). */
  valueText: (value: number) => string;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
}

/**
 * Range slider. It follows the finger while moving and sends the value
 * only when the move ends, so dragging does not save the settings at every
 * step. A new saved value replaces the draft.
 */
export function Slider({
  value,
  onCommit,
  labelledBy,
  valueText,
  min = 0,
  max = 100,
  step = 5,
  disabled,
}: SliderProps) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);

  const commit = () => {
    if (draft !== value) onCommit(draft);
  };
  // Share of the way along the track; the CSS turns it into the thumb's
  // centre, which only travels between half a thumb from each end.
  const ratio = max > min ? Math.min(1, Math.max(0, (draft - min) / (max - min))) : 0;

  return (
    <span className="curseur">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={draft}
        disabled={disabled}
        aria-labelledby={labelledBy}
        aria-valuetext={valueText(draft)}
        style={{ "--ratio": ratio } as CSSProperties}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
      <output className="num" aria-hidden="true">
        {valueText(draft)}
      </output>
    </span>
  );
}
