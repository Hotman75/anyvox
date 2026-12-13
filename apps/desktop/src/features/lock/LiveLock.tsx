import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import "./lock.css";

interface LiveLockProps {
  /** Lets the locked field point to it with `aria-describedby`. */
  id?: string;
  className?: string;
}

/**
 * "Stop to change": shown by a field that cannot change while translating
 * (the engine answers `locked_while_live`). The field is disabled by its
 * owner; this only tells why.
 */
export function LiveLock({ id, className }: LiveLockProps) {
  const { t } = useTranslation();
  return (
    <span id={id} className={className ? `livelock ${className}` : "livelock"}>
      <Icon name="lock" />
      {t("lock.stopToChange")}
    </span>
  );
}
