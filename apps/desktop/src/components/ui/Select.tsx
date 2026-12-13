import { type FocusEvent, type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

export interface SelectOption {
  value: string;
  label: string;
}

interface SelectProps {
  options: SelectOption[];
  value: string;
  onChange: (value: string) => void;
  labelledBy: string;
  /** Shown when `value` is not among the options (a device unplugged…). */
  fallbackLabel?: string;
  icon?: IconName;
  className?: string;
  /** The list cannot be opened (the caller tells why). */
  disabled?: boolean;
  /** Id of a hint that describes the control. */
  describedBy?: string;
}

/**
 * Drop-down list for settings (short lists, no search). The button is
 * named by its label and its value; the focus stays on it while the list
 * is open (`aria-activedescendant`) and comes back to it when it closes.
 */
export function Select({
  options,
  value,
  onChange,
  labelledBy,
  fallbackLabel,
  icon,
  className,
  disabled = false,
  describedBy,
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const listId = useId();
  const valueId = useId();
  const current = options.find((o) => o.value === value);
  const optionId = (i: number) => `${listId}-${i}`;

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  const close = () => {
    setOpen(false);
    button.current?.focus();
  };

  const choose = (v: string) => {
    close();
    if (v !== value) onChange(v);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        setActive(Math.max(0, options.findIndex((o) => o.value === value)));
        setOpen(true);
      }
      return;
    }
    if (e.key === "Escape") close();
    else if (e.key === "ArrowDown") setActive((a) => Math.min(options.length - 1, a + 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
    else if (e.key === "Home") setActive(0);
    else if (e.key === "End") setActive(options.length - 1);
    else if (e.key === "Enter" || e.key === " ") {
      const option = options[active];
      if (option) choose(option.value);
    } else return;
    e.preventDefault();
  };

  // The list closes when the focus leaves the control (Tab, a click elsewhere).
  const onBlur = (e: FocusEvent) => {
    if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
  };

  return (
    <div
      ref={root}
      className={className ? `relative ${className}` : "relative"}
      onBlur={onBlur}
    >
      <button
        ref={button}
        type="button"
        className={open ? "sel sm open" : "sel sm"}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listId}
        aria-describedby={describedBy}
        disabled={disabled}
        aria-labelledby={`${labelledBy} ${valueId}`}
        aria-activedescendant={open && options[active] ? optionId(active) : undefined}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={onKeyDown}
      >
        {icon && <Icon name={icon} />}
        <span id={valueId}>{current?.label ?? fallbackLabel ?? ""}</span>
        <Icon name="chev" />
      </button>
      {open && (
        <div className="menu">
          <div className="list" role="listbox" id={listId} aria-labelledby={labelledBy}>
            {options.map((o, i) => (
              <div
                key={o.value}
                id={optionId(i)}
                role="option"
                aria-selected={o.value === value}
                className={i === active ? "opt active" : "opt"}
                onMouseEnter={() => setActive(i)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => choose(o.value)}
              >
                <span>{o.label}</span>
                {o.value === value && <Icon name="check" />}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
