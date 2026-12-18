import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

/** The five steps after the welcome screen, in order. */
export const STEPS = ["languages", "connection", "tryVoice", "people", "calls"] as const;

/**
 * Progress through the walkthrough: done steps ticked, the current one in
 * the accent colour and marked `aria-current="step"`. `current` counts
 * from 1.
 */
export function StepIndicator({ current }: { current: number }) {
  const { t } = useTranslation();
  return (
    <ol className="onb-steps" aria-label={t("onboarding.steps.label")}>
      {STEPS.map((step, i) => {
        const n = i + 1;
        const done = n < current;
        const on = n === current;
        return (
          <li
            key={step}
            className={["onb-st", done ? "fait" : "", on ? "on" : ""].filter(Boolean).join(" ")}
            aria-current={on ? "step" : undefined}
          >
            <i aria-hidden="true">{done ? <Icon name="check" /> : n}</i>
            {t(`onboarding.steps.${step}`)}
            {done && <span className="sr-only-text">{`, ${t("onboarding.steps.done")}`}</span>}
          </li>
        );
      })}
    </ol>
  );
}
