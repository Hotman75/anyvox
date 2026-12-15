import type { ReactNode, Ref } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { flagUrl } from "../../lib/flags";
import { type LanguageOption, optionFor } from "../../lib/languages";
import { LanguageFlag } from "./LanguageFlag";
import "./language-button.css";

interface LanguageButtonProps {
  /** Prefix of the ids: `<prefix>-label`, `<prefix>-value`, `<prefix>-list`. */
  idPrefix: string;
  label: string;
  /** Chosen language; `null` shows "Choose". */
  code: string | null;
  options: LanguageOption[];
  open: boolean;
  onClick: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
  /** Id of a hint that describes the button. */
  describedBy?: string;
  /** Shown under the button (a hint). */
  children?: ReactNode;
}

/** Labelled button showing a language, that opens its menu (`<prefix>-list`). */
export function LanguageButton({
  idPrefix,
  label,
  code,
  options,
  open,
  onClick,
  buttonRef,
  describedBy,
  children,
}: LanguageButtonProps) {
  const { t, i18n } = useTranslation();
  const option = code ? optionFor(options, code, i18n.language) : undefined;
  const labelId = `${idPrefix}-label`;
  const valueId = `${idPrefix}-value`;
  return (
    <div className="field">
      <span className="lbl" id={labelId}>
        {label}
      </span>
      <button
        ref={buttonRef}
        type="button"
        className={open ? "sel lang open" : "sel lang"}
        aria-labelledby={`${labelId} ${valueId}`}
        aria-describedby={describedBy}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={`${idPrefix}-list`}
        onClick={onClick}
      >
        {option ? (
          <>
            <LanguageFlag code={option.code} region={option.region} />
            {/* The flag already tells the language; the short code only
                stands in for it when there is none, to leave room for the
                whole name. */}
            {!(option.region && flagUrl(option.region)) && (
              <b className="code" aria-hidden="true">
                {option.badge}
              </b>
            )}
            <span className="nom" id={valueId} title={option.name}>
              {option.name}
            </span>
          </>
        ) : (
          <span className="placeholder" id={valueId}>
            {t("languages.choose")}
          </span>
        )}
        <Icon name="chev" />
      </button>
      {children}
    </div>
  );
}
