import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";

/** The modes a user picks ("try my voice" is started from the settings). */
export type Mode = "call" | "listen" | "speak";

/** Id of the panel showing what the open tab holds. */
export const MODE_PANEL_ID = "mode-panel";

interface ModeTabsProps {
  value: Mode;
  onChange: (mode: Mode) => void;
}

/**
 * Call / Listen / Speak. While translating, another tab is only looked at
 * (`useModeTabs`): the translation goes on.
 */
export function ModeTabs({ value, onChange }: ModeTabsProps) {
  const { t } = useTranslation();
  return (
    <Segmented<Mode>
      role="tablist"
      panelId={MODE_PANEL_ID}
      label={t("modes.label")}
      value={value}
      onChange={(mode) => {
        if (mode !== value) onChange(mode);
      }}
      options={[
        { value: "call", label: t("modes.call"), icon: "phone" },
        { value: "listen", label: t("modes.listen"), icon: "head" },
        { value: "speak", label: t("modes.speak"), icon: "mic" },
      ]}
    />
  );
}
