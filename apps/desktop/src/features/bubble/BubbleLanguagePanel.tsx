import { type FocusEvent, type RefObject, useCallback, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useDismiss } from "../../components/ui/useDismiss";
import { languageNameInSentence, languageOptions, supportedCode } from "../../lib/languages";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import { useLanguageCatalog } from "../../state/languageCatalog";
import { LanguageChangeConfirm } from "../languages/LanguageChangeConfirm";
import { LanguageMenu } from "../languages/LanguageMenu";
import { LANGUAGE_ROLES, type LanguageRoles } from "../languages/languageRoles";
import { useFavoriteLanguages } from "../languages/useFavoriteLanguages";
import { menuId } from "./BubbleLanguageButtons";
import type { PanelPlacement } from "./panelPlacement";
import type { BubbleLanguages } from "./useBubbleLanguages";
import "./bubble-languages.css";

interface BubbleLanguagePanelProps {
  languages: BubbleLanguages;
  /** What the two languages are for in this mode. */
  roles: LanguageRoles;
  recent: string[];
  /** Saved favorite languages, listed first. */
  favorites: string[];
  /** The panel itself (measured to place it). */
  panelRef: RefObject<HTMLDivElement | null>;
  /** Above or under the bubble; `null` while measured, out of the flow and unseen. */
  placement: PanelPlacement | null;
}

/**
 * Under the bubble (above it when the screen has no room below): the
 * language menu, then the question asked before a change while translating.
 * The window grows to hold it (the bubble fits the window to the bubble and
 * this panel) and shrinks back once closed.
 * The menu closes on Escape, on a choice, on a click outside it and when
 * the window loses the focus.
 */
export function BubbleLanguagePanel({
  languages,
  roles,
  recent,
  favorites: saved,
  panelRef: panel,
  placement,
}: BubbleLanguagePanelProps) {
  const { t, i18n } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const report = useCallback((e: unknown) => setError(errorCode(e)), [setError]);
  const { favorites, toggle } = useFavoriteLanguages(saved, report);
  const catalog = useLanguageCatalog();
  const options = useMemo(() => languageOptions(i18n.language, catalog), [i18n.language, catalog]);
  const { open, pending, current, close, isButton } = languages;

  // A press elsewhere (the bubble's drag area included) closes the menu, as
  // do Escape and leaving the window. Same closing as any other: the panel
  // goes and the window fits the bubble alone again.
  useDismiss(
    open !== null,
    (target) => (panel.current?.contains(target) ?? false) || isButton(target),
    (reason) => close(reason === "escape"),
    { windowBlur: true },
  );

  // Tab out of the menu closes it (a click outside is handled above).
  const onBlur = (e: FocusEvent) => {
    const to = e.relatedTarget as Node | null;
    if (open && to && !panel.current?.contains(to) && !isButton(to)) close(false);
  };

  if (!open && !pending) return null;

  const selected = open ? current[open] : undefined;
  return (
    <div
      className={placement ? `bulle-panneau ${placement}` : "bulle-panneau mesure"}
      ref={panel}
      onBlur={onBlur}
    >
      {open && (
        <LanguageMenu
          id={menuId(open)}
          label={t(LANGUAGE_ROLES[roles].labels[open])}
          options={options}
          recent={recent}
          favorites={favorites}
          onToggleFavorite={toggle}
          selected={selected === undefined ? null : (supportedCode(selected, catalog) ?? selected)}
          onChoose={languages.choose}
          onClose={() => close(true)}
        />
      )}
      {pending && (
        <LanguageChangeConfirm
          language={languageNameInSentence(pending.code, i18n.language)}
          onConfirm={languages.confirm}
          onCancel={languages.cancel}
        />
      )}
    </div>
  );
}
