import { useTranslation } from "react-i18next";
import { formatTimer, splitDuration } from "../../lib/duration";

/** Time since translation was switched on (the engine counts it). */
export function LiveTimer({ elapsedMs }: { elapsedMs: number }) {
  const { t } = useTranslation();
  return (
    <div className="time num" role="timer" aria-label={t("call.elapsed", splitDuration(elapsedMs))}>
      {formatTimer(elapsedMs)}
    </div>
  );
}
