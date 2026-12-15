import { useTranslation } from "react-i18next";
import type { Usage } from "../../ipc/types";
import { splitDuration } from "../../lib/duration";
import { UsagePeriods } from "./UsagePeriods";

/** Time of voice sent for translation, per period. */
export function TranslatedTime({ usage }: { usage: Usage }) {
  const { t } = useTranslation();
  const duration = (ms: number) => {
    const { hours, minutes } = splitDuration(ms);
    return hours > 0
      ? t("usage.hoursMinutes", { hours, minutes: String(minutes).padStart(2, "0") })
      : t("usage.minutes", { count: minutes });
  };
  return (
    <>
      <h2>{t("usage.translatedTime")}</h2>
      <UsagePeriods usage={usage} figure={(totals) => duration(totals.sentAudioMs)} />
      <p className="pied">{t("usage.note")}</p>
    </>
  );
}
