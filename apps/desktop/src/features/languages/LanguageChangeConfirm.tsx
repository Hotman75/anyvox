import { type KeyboardEvent, useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import "./language-confirm.css";

interface LanguageChangeConfirmProps {
  /** Name of the language about to be applied. */
  language: string;
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * Light confirmation, inline (no modal), when a language changes while
 * translating: the session restarts, so a stray click should not do it. The
 * focus starts on Cancel; Escape cancels.
 */
export function LanguageChangeConfirm({
  language,
  onConfirm,
  onCancel,
}: LanguageChangeConfirmProps) {
  const { t } = useTranslation();
  const titleId = useId();
  const textId = useId();
  const cancel = useRef<HTMLButtonElement>(null);

  useEffect(() => cancel.current?.focus(), []);

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    onCancel();
  };

  return (
    <div
      className="langconfirm"
      role="alertdialog"
      aria-labelledby={titleId}
      aria-describedby={textId}
      onKeyDown={onKeyDown}
    >
      <Icon name="refresh" />
      <div className="langconfirm-b">
        <b id={titleId}>{t("languageChange.title", { language })}</b>
        <small id={textId}>{t("languageChange.text")}</small>
      </div>
      <div className="langconfirm-a">
        <button ref={cancel} type="button" className="btn sec" onClick={onCancel}>
          {t("languageChange.cancel")}
        </button>
        <button type="button" className="btn" onClick={onConfirm}>
          {t("languageChange.confirm")}
        </button>
      </div>
    </div>
  );
}
