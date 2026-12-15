import { useTranslation } from "react-i18next";
import type { Pricing } from "../../ipc/types";
import { Row } from "./Row";

interface FreeTierLimitsProps {
  /** Most input tokens used within a minute today. */
  peak: number;
  pricing: Pricing;
  /** Opens the section about keys. */
  onOpenKey: () => void;
}

/** Limits of Google's free tier, and how close today's peak came. */
export function FreeTierLimits({ peak, pricing, onOpenKey }: FreeTierLimitsProps) {
  const { t, i18n } = useTranslation();
  const limit = pricing.freeInputTokensPerMinute;
  const share = limit > 0 ? peak / limit : 0;
  const percent = new Intl.NumberFormat(i18n.language, {
    style: "percent",
    maximumFractionDigits: 0,
  }).format(share);
  return (
    <>
      <h2>{t("usage.free.limits")}</h2>
      <div className="group">
        <Row id="u-minute" title={t("usage.free.perMinute")} hint={t("usage.free.perMinuteHint")}>
          <span className="debit">
            <progress aria-labelledby="u-minute" value={Math.min(1, share)} max={1} />
            <small>{t("usage.free.peak", { percent })}</small>
          </span>
        </Row>
        <Row title={t("usage.free.perDay")} hint={t("usage.free.perDayHint")} />
      </div>
      <p className="pied">
        {t("usage.free.more")}{" "}
        <button type="button" className="lien" onClick={onOpenKey}>
          {t("usage.free.learnMore")}
        </button>
      </p>
    </>
  );
}
