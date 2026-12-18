import { useTranslation } from "react-i18next";
import { ChoiceField } from "../../components/ui/ChoiceField";
import type { CallScope } from "../../ipc/types";

interface ScopeSelectorProps {
  value: CallScope;
  /** Windows can capture one application's sound (the other side). */
  appCapture: boolean;
  /** Without the explanation: room is short while translating. */
  compact?: boolean;
  onChange: (scope: CallScope) => void;
}

/**
 * Who a call translates: both, my voice, or the other person. Changeable
 * while translating: only the chain concerned starts or stops.
 */
export function ScopeSelector({ value, appCapture, compact = false, onChange }: ScopeSelectorProps) {
  const { t } = useTranslation();
  return (
    <ChoiceField<CallScope>
      label={t("scope.label")}
      value={value}
      onChange={onChange}
      hint={
        !appCapture
          ? t("start.notes.listenUnsupported")
          : compact
            ? undefined
            : t(`scope.${value}Hint`)
      }
      options={[
        { value: "both", label: t("scope.both"), disabled: !appCapture },
        { value: "mine", label: t("scope.mine") },
        { value: "other", label: t("scope.other"), disabled: !appCapture },
      ]}
    />
  );
}
