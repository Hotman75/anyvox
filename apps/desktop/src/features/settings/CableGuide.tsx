import { useTranslation } from "react-i18next";

/** How to set up the virtual cable, step by step. */
export function CableGuide({ installed }: { installed: boolean }) {
  const { t } = useTranslation();
  const steps = installed ? ["select", "check"] : ["install", "restart", "select", "check"];
  return (
    <div className="guide" role="region" aria-label={t("audio.howTo")}>
      <ol className="etapes">
        {steps.map((step, i) => (
          <li key={step}>
            <b>{i + 1}</b>
            <span>{t(`audio.guide.${step}`)}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
