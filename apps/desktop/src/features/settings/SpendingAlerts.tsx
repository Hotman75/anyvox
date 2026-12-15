import { useTranslation } from "react-i18next";
import { Switch } from "../../components/ui/Switch";
import { setDailyCap, setMonthlyCap, setNotifySpending, setStopAtCap } from "../../ipc/settings";
import type { Settings } from "../../ipc/types";
import { AmountField } from "./AmountField";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

/** Spending thresholds, and what happens when one is reached. */
export function SpendingAlerts({ settings }: { settings: Settings }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  const refuse = () => run(Promise.reject("invalid_argument"));
  return (
    <>
      <h2>{t("usage.paid.alerts")}</h2>
      <div className="group">
        <Row id="u-daily" title={t("usage.paid.daily")}>
          <AmountField
            labelledBy="u-daily"
            value={settings.dailyCapUsdMicros}
            onCommit={(cap) => run(setDailyCap(cap))}
            onInvalid={refuse}
          />
        </Row>
        <Row
          id="u-monthly"
          title={t("usage.paid.monthly")}
          hint={t("usage.paid.monthlyHint")}
          hintId="u-monthly-hint"
        >
          <AmountField
            labelledBy="u-monthly"
            describedBy="u-monthly-hint"
            value={settings.monthlyCapUsdMicros}
            onCommit={(cap) => run(setMonthlyCap(cap))}
            onInvalid={refuse}
          />
        </Row>
        <Row id="u-notify" title={t("usage.paid.notify")}>
          <Switch
            labelledBy="u-notify"
            checked={settings.notifySpending}
            onChange={(on) => run(setNotifySpending(on))}
          />
        </Row>
        <Row id="u-stop" title={t("usage.paid.stop")} hint={t("usage.paid.stopHint")}>
          <Switch
            labelledBy="u-stop"
            checked={settings.stopAtCap}
            onChange={(on) => run(setStopAtCap(on))}
          />
        </Row>
      </div>
      <SectionError code={error} onDismiss={clear} />
    </>
  );
}
