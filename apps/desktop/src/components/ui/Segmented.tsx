import { type KeyboardEvent, useRef } from "react";
import { useTranslation } from "react-i18next";
import { moveTarget } from "../../lib/arrowKeys";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

export interface SegmentOption<T extends string> {
  value: T;
  label: string;
  icon?: IconName;
  /** Shown but not selectable yet, with a "soon" tag. */
  soon?: boolean;
  /** Shown but not selectable now (no "soon" tag). */
  disabled?: boolean;
}

interface SegmentedProps<T extends string> {
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  /** `tablist` for the mode tabs, `radiogroup` for a setting. */
  role: "tablist" | "radiogroup";
  label?: string;
  labelledBy?: string;
  /** Id of a hint that describes the whole control. */
  describedBy?: string;
  /** Turns every option off, the selected one included. */
  disabled?: boolean;
  className?: string;
  /** Id of the panel the tabs show (`tablist`). */
  panelId?: string;
}

/**
 * Segmented control of the mock-ups. One stop in the tab order; arrows,
 * Home and End move to the next selectable option (those marked "soon" or
 * disabled are skipped) and select it. Tabs are only reached that way: Enter
 * or Space opens them, as changing the mode has effects.
 */
export function Segmented<T extends string>({
  options,
  value,
  onChange,
  role,
  label,
  labelledBy,
  describedBy,
  disabled = false,
  className,
  panelId,
}: SegmentedProps<T>) {
  const { t } = useTranslation();
  const itemRole = role === "tablist" ? "tab" : "radio";
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const off = (o: SegmentOption<T>) => disabled || o.soon === true || o.disabled === true;
  // The tab stop stays on the selected option; should it be off, on the
  // first usable one.
  const selectedUsable = options.some((o) => o.value === value && !off(o));
  const tabStop = selectedUsable ? value : options.find((o) => !off(o))?.value;

  const onKeyDown = (e: KeyboardEvent) => {
    const usable = options.map((o, i) => (off(o) ? -1 : i)).filter((i) => i >= 0);
    // Tabs move from the focused one, which may not be the open one.
    const from =
      role === "tablist"
        ? buttons.current.findIndex((b) => b !== null && b === document.activeElement)
        : options.findIndex((o) => o.value === value);
    const next = moveTarget(e.key, usable.indexOf(from), usable.length);
    if (next === null) return;
    e.preventDefault();
    const index = usable[next]!;
    buttons.current[index]?.focus();
    const option = options[index]!;
    if (role === "radiogroup" && option.value !== value) onChange(option.value);
  };

  return (
    <div
      className={className ? `seg ${className}` : "seg"}
      role={role}
      aria-label={label}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      aria-disabled={disabled || undefined}
      onKeyDown={onKeyDown}
    >
      {options.map((o, i) => {
        const selected = o.value === value;
        return (
          <button
            key={o.value}
            ref={(el) => {
              buttons.current[i] = el;
            }}
            type="button"
            role={itemRole}
            aria-controls={itemRole === "tab" && selected ? panelId : undefined}
            aria-selected={itemRole === "tab" ? selected : undefined}
            aria-checked={itemRole === "radio" ? selected : undefined}
            tabIndex={o.value === tabStop ? 0 : -1}
            disabled={off(o)}
            title={o.soon ? t("common.soonHint") : undefined}
            onClick={() => onChange(o.value)}
          >
            {o.icon && <Icon name={o.icon} />}
            {o.label}
            {o.soon && <span className="soon">{t("common.soon")}</span>}
          </button>
        );
      })}
    </div>
  );
}
