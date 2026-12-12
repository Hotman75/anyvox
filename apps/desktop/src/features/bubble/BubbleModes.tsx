import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { IconName } from "../../components/ui/icons";
import type { Mode } from "../mode-tabs/ModeTabs";

const MODES: { value: Mode; icon: IconName; soon: boolean }[] = [
  { value: "call", icon: "phone", soon: false },
  { value: "listen", icon: "head", soon: true },
  { value: "record", icon: "mic", soon: true },
];

/** Mode icons of the bubble. Only Call exists in this version. */
export function BubbleModes() {
  const { t } = useTranslation();
  return (
    <div className="mini" role="group" aria-label={t("modes.label")}>
      {MODES.map((m) => (
        <button
          key={m.value}
          type="button"
          aria-pressed={m.value === "call"}
          aria-label={t(`modes.${m.value}`)}
          title={m.soon ? `${t(`modes.${m.value}`)} · ${t("common.soonHint")}` : t(`modes.${m.value}`)}
          disabled={m.soon}
        >
          <Icon name={m.icon} />
        </button>
      ))}
    </div>
  );
}
