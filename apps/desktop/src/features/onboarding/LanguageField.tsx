import { type FocusEvent, type ReactNode, useEffect, useRef, useState } from "react";
import type { LanguageOption } from "../../lib/languages";
import { LanguageButton } from "../languages/LanguageButton";
import { LanguageMenu } from "../languages/LanguageMenu";

interface LanguageFieldProps {
  idPrefix: string;
  label: string;
  code: string | null;
  options: LanguageOption[];
  recent: string[];
  /**
   * Favorite languages, listed first in the menu. Required with the star:
   * a star toggled over a missing list would replace the saved one.
   */
  favorites: string[];
  /** Stars or unstars a language of the menu. */
  onToggleFavorite: (code: string) => void;
  onChoose: (code: string) => void;
  describedBy?: string;
  /** Shown under the button (a hint). */
  children?: ReactNode;
}

/**
 * One language, chosen from the searchable menu of the main window. The
 * choice stays local: the walkthrough sends the pair once both are set.
 */
export function LanguageField({
  idPrefix,
  label,
  code,
  options,
  recent,
  favorites,
  onToggleFavorite,
  onChoose,
  describedBy,
  children,
}: LanguageFieldProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  const closeMenu = () => {
    setOpen(false);
    button.current?.focus();
  };

  // The menu closes when the focus leaves the field (Tab, a click elsewhere).
  const onBlur = (e: FocusEvent) => {
    if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(false);
  };

  return (
    <div className="onb-lang" ref={root} onBlur={onBlur}>
      <LanguageButton
        idPrefix={idPrefix}
        label={label}
        code={code}
        options={options}
        open={open}
        buttonRef={button}
        describedBy={describedBy}
        onClick={() => setOpen(!open)}
      >
        {children}
      </LanguageButton>
      {open && (
        <LanguageMenu
          id={`${idPrefix}-list`}
          label={label}
          options={options}
          recent={recent}
          favorites={favorites}
          onToggleFavorite={onToggleFavorite}
          selected={code}
          onChoose={(chosen) => {
            closeMenu();
            onChoose(chosen);
          }}
          onClose={closeMenu}
        />
      )}
    </div>
  );
}
