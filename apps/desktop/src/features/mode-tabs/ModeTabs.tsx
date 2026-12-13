import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import { setMode } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";

/** The modes a user picks ("try my voice" is started from the settings). */
export type Mode = "call" | "listen" | "speak";

/**
 * Call / Listen / Speak. Changing mode stops the translation of the current
 * one (the engine does it).
 */
export function ModeTabs() {
  const { t } = useTranslation();
  const engineMode = useEngine((s) => s.snapshot?.mode);
  const setError = useEngine((s) => s.setError);
  const value: Mode = engineMode === "listen" || engineMode === "speak" ? engineMode : "call";
  const change = (mode: Mode) => {
    if (mode === value) return;
    setMode(mode).catch((e: unknown) => setError(errorCode(e)));
  };
  return (
    <Segmented<Mode>
      role="tablist"
      label={t("modes.label")}
      value={value}
      onChange={change}
      options={[
        { value: "call", label: t("modes.call"), icon: "phone" },
        { value: "listen", label: t("modes.listen"), icon: "head" },
        { value: "speak", label: t("modes.speak"), icon: "mic" },
      ]}
    />
  );
}
