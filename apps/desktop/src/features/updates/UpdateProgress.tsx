import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { UpdateStatus } from "../../ipc/types";
import "./updates.css";

/**
 * An accepted update under way: the share downloaded (a moving bar when
 * unknown), then that Anyvox is about to close.
 */
export function UpdateProgress({ status }: { status: UpdateStatus }) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  // Takes the place of the button just pressed: the keyboard goes on from here.
  useEffect(() => {
    if (document.activeElement === document.body) box.current?.focus({ preventScroll: true });
  }, []);
  const installing = status.stage === "installing";
  const label = t(installing ? "updates.installing" : "updates.downloading", {
    version: status.version,
  });
  return (
    <div ref={box} className="maj-avance" tabIndex={-1}>
      <p>
        <span>{label}</span>
        {/* Read from the bar: announced at each percent otherwise. */}
        {!installing && status.progress !== null && (
          <span className="pct" aria-hidden="true">
            {t("updates.percent", { value: status.progress })}
          </span>
        )}
      </p>
      <progress
        aria-label={label}
        max={100}
        value={installing ? undefined : (status.progress ?? undefined)}
      />
    </div>
  );
}
