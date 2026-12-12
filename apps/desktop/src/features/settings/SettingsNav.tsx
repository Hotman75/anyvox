import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { SettingsSection } from "../../ipc/window";
import { VISIBLE_SECTIONS } from "./sections";

interface SettingsNavProps {
  current: SettingsSection;
  onSelect: (section: SettingsSection) => void;
}

export function SettingsNav({ current, onSelect }: SettingsNavProps) {
  const { t } = useTranslation();
  return (
    <nav className="nav" aria-label={t("settings.sections")}>
      {VISIBLE_SECTIONS.map((s) => (
        <button
          key={s.id}
          type="button"
          aria-current={s.id === current ? "page" : undefined}
          onClick={() => onSelect(s.id)}
        >
          <Icon name={s.icon} />
          {t(`settings.nav.${s.id}`)}
        </button>
      ))}
    </nav>
  );
}
