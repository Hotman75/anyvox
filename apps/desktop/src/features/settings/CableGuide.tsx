import { useTranslation } from "react-i18next";

const STEPS = ["install", "restart", "select", "check"] as const;

/** How to set up the virtual cable, step by step, from the first one left. */
export function CableGuide({ from }: { from: (typeof STEPS)[number] }) {
  const { t } = useTranslation();
  return (
    <div className="guide" role="region" aria-label={t("audio.howTo")}>
      <ol className="etapes">
        {STEPS.slice(STEPS.indexOf(from)).map((step, i) => (
          <li key={step}>
            <b>{i + 1}</b>
            <span>{t(`audio.guide.${step}`)}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
