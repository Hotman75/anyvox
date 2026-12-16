import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { ErrorCode } from "../../ipc/types";

/** Nothing went wrong: the user said no, or it is only a matter of waiting. */
const CALM: ErrorCode[] = ["cable_declined", "cable_busy", "cable_closing"];

/** Why the cable was not installed. */
export function CableAlert({ code }: { code: ErrorCode }) {
  const { t } = useTranslation();
  const calm = CALM.includes(code);
  return (
    <p className={calm ? "cable-alert" : "cable-alert err"} role="alert">
      <Icon name={calm ? "info" : "err"} />
      <span>{t(`errors.${code}`, { defaultValue: t("errors.unknown") })}</span>
    </p>
  );
}
