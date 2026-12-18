import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { SettingsSection } from "../../ipc/window";
import { VISIBLE_SECTIONS } from "./sections";

interface SettingsMenuProps {
  /** Section just left: the keyboard goes on from its line. */
  from: SettingsSection | null;
  onSelect: (section: SettingsSection) => void;
}

/** List of the sections, alone in a narrow window. */
export function SettingsMenu({ from, onSelect }: SettingsMenuProps) {
  const { t } = useTranslation();
  const start = useRef<HTMLButtonElement>(null);
  useEffect(() => start.current?.focus({ preventScroll: true }), []);
  return (
    <nav className="reg-menu group" aria-label={t("settings.sections")}>
      {VISIBLE_SECTIONS.map((s, i) => (
        <button
          key={s.id}
          ref={s.id === from || (from === null && i === 0) ? start : undefined}
          type="button"
          onClick={() => onSelect(s.id)}
        >
          <span className="ico">
            <Icon name={s.icon} />
          </span>
          <span className="tx">
            <b>{t(`settings.nav.${s.id}`)}</b>
            <small>{t(`settings.about.${s.id}`)}</small>
          </span>
          <Icon name="chev" />
        </button>
      ))}
    </nav>
  );
}
