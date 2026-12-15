import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { isWeak, type LiveConnection } from "../../lib/connection";
import "./live-status.css";

interface LiveChipsProps {
  connection: LiveConnection;
}

/** Red "Translating" chip, plus a warning chip naming what goes badly. */
export function LiveChips({ connection }: LiveChipsProps) {
  const { t } = useTranslation();
  return (
    <div className="chips">
      <span className="livechip" role="status">
        <i className="dot" />
        {t("call.live")}
      </span>
      {connection !== "ok" && (
        <span className="warnchip" role="status">
          <Icon name="warn" />
          {t(isWeak(connection) ? `call.weak.${connection}.short` : "call.reconnecting")}
        </span>
      )}
    </div>
  );
}
