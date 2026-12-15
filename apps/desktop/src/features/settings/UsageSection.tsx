import { useTranslation } from "react-i18next";
import type { Snapshot } from "../../ipc/types";
import { EstimatedCost } from "./EstimatedCost";
import { FreeTierCard } from "./FreeTierCard";
import { FreeTierLimits } from "./FreeTierLimits";
import { SavedUsageNote } from "./SavedUsageNote";
import { SpendingAlerts } from "./SpendingAlerts";
import { TranslatedTime } from "./TranslatedTime";

interface UsageSectionProps {
  snapshot: Snapshot;
  /** Opens the section about keys. */
  onOpenKey: () => void;
}

/**
 * Usage with the key in use: the free tier's limits, without any amount, or
 * a paid key's estimated cost and spending alerts. The only place that
 * shows a cost.
 */
export function UsageSection({ snapshot, onOpenKey }: UsageSectionProps) {
  const { t, i18n } = useTranslation();
  const { usage, savedUsage, pricing, settings, apiKeys } = snapshot;
  const paid = apiKeys.active === "paid";
  // Local midnight: a date alone would be read in UTC, a day off westwards.
  const date = new Date(`${pricing.retrieved}T00:00:00`);
  return (
    <section aria-labelledby="usage-title">
      <h1 id="usage-title">{t("settings.nav.usage")}</h1>
      <SavedUsageNote state={savedUsage} />
      {paid ? <EstimatedCost usage={usage} /> : <FreeTierCard />}
      <TranslatedTime usage={usage} />
      {paid ? (
        <>
          <SpendingAlerts settings={settings} />
          {!Number.isNaN(date.getTime()) && (
            <p className="pied">
              {t("usage.paid.note", {
                date: new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" }).format(date),
              })}
            </p>
          )}
        </>
      ) : (
        <FreeTierLimits peak={usage.peakInputPerMinute} pricing={pricing} onOpenKey={onOpenKey} />
      )}
    </section>
  );
}
