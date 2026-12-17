import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import "./progress.css";

interface ProgressLineProps {
  label: string;
  /** Share done; `null` when unknown: a moving bar. */
  percent: number | null;
}

/** Something under way, in place of the button that started it. */
export function ProgressLine({ label, percent }: ProgressLineProps) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  // Takes the place of the button just pressed: the keyboard goes on from here.
  useEffect(() => {
    if (document.activeElement === document.body) box.current?.focus({ preventScroll: true });
  }, []);
  return (
    <div ref={box} className="avance" tabIndex={-1}>
      <p>
        <span>{label}</span>
        {/* Read from the bar: announced at each percent otherwise. */}
        {percent !== null && (
          <span className="pct" aria-hidden="true">
            {t("updates.percent", { value: percent })}
          </span>
        )}
      </p>
      <progress aria-label={label} max={100} value={percent ?? undefined} />
    </div>
  );
}
