import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";

export type Mode = "call" | "listen" | "record";

/** Call / Listen / Record. Only Call exists in this version. */
export function ModeTabs() {
  const { t } = useTranslation();
  return (
    <Segmented<Mode>
      role="tablist"
      label={t("modes.label")}
      value="call"
      onChange={() => {}}
      options={[
        { value: "call", label: t("modes.call"), icon: "phone" },
        { value: "listen", label: t("modes.listen"), icon: "head", soon: true },
        { value: "record", label: t("modes.record"), icon: "mic", soon: true },
      ]}
    />
  );
}
