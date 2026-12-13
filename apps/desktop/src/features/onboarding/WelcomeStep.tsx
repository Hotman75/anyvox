import type { Ref } from "react";
import { useTranslation } from "react-i18next";
import appIcon from "../../assets/app-icon.svg";
import wordmarkDark from "../../assets/wordmark-dark.svg";
import wordmarkLight from "../../assets/wordmark-light.svg";

interface WelcomeStepProps {
  headingRef: Ref<HTMLHeadingElement>;
  onStart: () => void;
}

/** Welcome screen: the logo, what Anyvox does and "Get started". */
export function WelcomeStep({ headingRef, onStart }: WelcomeStepProps) {
  const { t } = useTranslation();
  return (
    <div className="onb-accueil">
      <div className="onb-logo">
        <img className="onb-logo-ic" src={appIcon} alt="" />
        <img className="onb-logo-nom only-dark" src={wordmarkDark} alt="Anyvox" />
        <img className="onb-logo-nom only-light" src={wordmarkLight} alt="Anyvox" />
      </div>
      <h1 ref={headingRef} tabIndex={-1}>
        {t("onboarding.welcome.title")}
      </h1>
      <p>{t("onboarding.welcome.text")}</p>
      <button type="button" className="btn lg" onClick={onStart}>
        {t("onboarding.welcome.start")}
      </button>
      <small>{t("onboarding.welcome.duration")}</small>
    </div>
  );
}
