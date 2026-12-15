import { useTranslation } from "react-i18next";
import type { Usage, UsageTotals } from "../../ipc/types";

const PERIODS = ["session", "today", "month"] as const;

interface UsagePeriodsProps {
  usage: Usage;
  /** Text of the figure shown for a period. */
  figure: (totals: UsageTotals) => string;
}

/** One figure for this session, today and this month, side by side. */
export function UsagePeriods({ usage, figure }: UsagePeriodsProps) {
  const { t } = useTranslation();
  return (
    <div className="group trois">
      {PERIODS.map((period) => (
        <div key={period}>
          <small>{t(`usage.${period}`)}</small>
          <b className="num">{figure(usage[period])}</b>
        </div>
      ))}
    </div>
  );
}
