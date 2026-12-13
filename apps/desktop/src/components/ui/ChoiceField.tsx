import { type CSSProperties, useId } from "react";
import { type SegmentOption, Segmented } from "./Segmented";
import "./choice.css";

interface ChoiceFieldProps<T extends string> {
  /** Visible name of the field ("Who is translated?"). */
  label: string;
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  /** Short explanation under the control. */
  hint?: string;
  /** Turns the whole field off. */
  disabled?: boolean;
  /** Why it is off; shown under the control and read out with it. */
  disabledReason?: string;
  className?: string;
}

/**
 * Labelled segmented choice ("Both · My voice · The other", "Continuous ·
 * Sentence by sentence"): one stop in the tab order, arrows move and select.
 * When off, it says why instead of just greying out.
 */
export function ChoiceField<T extends string>({
  label,
  options,
  value,
  onChange,
  hint,
  disabled = false,
  disabledReason,
  className,
}: ChoiceFieldProps<T>) {
  const labelId = useId();
  const noteId = useId();
  const note = disabled && disabledReason ? disabledReason : hint;
  const style = { "--choices": options.length } as CSSProperties;
  return (
    <div className={className ? `choice ${className}` : "choice"} style={style}>
      <div className="choice-l" id={labelId}>
        {label}
      </div>
      <Segmented<T>
        role="radiogroup"
        labelledBy={labelId}
        describedBy={note ? noteId : undefined}
        options={options}
        value={value}
        onChange={onChange}
        disabled={disabled}
      />
      {note && (
        <small id={noteId} className={disabled ? "choice-n off" : "choice-n"}>
          {note}
        </small>
      )}
    </div>
  );
}
