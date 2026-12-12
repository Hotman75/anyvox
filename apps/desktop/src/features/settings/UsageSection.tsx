import { useTranslation } from "react-i18next";
import type { Usage } from "../../ipc/types";
import { splitDuration } from "../../lib/duration";

/**
 * Translated time only. Tier, cost and alerts need price data that is not
 * in `data/` yet: that part stays hidden.
 */
export function UsageSection({ usage }: { usage: Usage }) {
  const { t } = useTranslation();
  const amount = (ms: number) => {
    const { hours, minutes } = splitDuration(ms);
    return hours > 0
      ? t("usage.hoursMinutes", { hours, minutes: String(minutes).padStart(2, "0") })
      : t("usage.minutes", { count: minutes });
  };
  const periods = [
    ["session", usage.session.sentAudioMs],
    ["today", usage.today.sentAudioMs],
    ["month", usage.month.sentAudioMs],
  ] as const;
  return (
    <section aria-labelledby="usage-title">
      <h1 id="usage-title">{t("settings.nav.usage")}</h1>
      <h2>{t("usage.translatedTime")}</h2>
      <div className="group trois">
        {periods.map(([period, ms]) => (
          <div key={period}>
            <small>{t(`usage.${period}`)}</small>
            <b className="num">{amount(ms)}</b>
          </div>
        ))}
      </div>
      <p className="pied">{t("usage.note")}</p>
    </section>
  );
}
