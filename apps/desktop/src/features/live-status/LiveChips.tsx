import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { isWeak, type LiveConnection } from "../../lib/connection";
import "./live-status.css";

interface LiveChipsProps {
  connection: LiveConnection;
  /** Translation is paused: one "Paused" chip, the connection aside. */
  paused?: boolean;
}

/**
 * Red "Translating" chip, plus a warning chip naming what goes badly; a
 * "Paused" chip alone while paused.
 */
export function LiveChips({ connection, paused = false }: LiveChipsProps) {
  const { t } = useTranslation();
  if (paused) {
    return (
      <div className="chips">
        <span className="pausechip" role="status">
          <Icon name="pause" />
          {t("call.paused")}
        </span>
      </div>
    );
  }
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
