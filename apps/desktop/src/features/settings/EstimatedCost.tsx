import { useTranslation } from "react-i18next";
import type { Usage } from "../../ipc/types";
import { CENT, formatUsd, isUnderOneCent } from "../../lib/money";
import { UsagePeriods } from "./UsagePeriods";

/** Estimated cost per period, in dollars: shown with a paid key only. */
export function EstimatedCost({ usage }: { usage: Usage }) {
  const { t, i18n } = useTranslation();
  const cost = (micros: number) =>
    isUnderOneCent(micros)
      ? t("usage.paid.lessThan", { amount: formatUsd(CENT, i18n.language) })
      : formatUsd(micros, i18n.language);
  return (
    <>
      <div className="titre-badge">
        <h2>{t("usage.paid.cost")}</h2>
        <span className="badge">{t("usage.paid.badge")}</span>
      </div>
      <UsagePeriods usage={usage} figure={(totals) => cost(totals.costUsdMicros)} />
    </>
  );
}
