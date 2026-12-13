import { useEffect, useRef, useState } from "react";
import { setOnboardingDone } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { SectionError } from "../settings/SectionError";
import { TitleBar } from "../title-bar/TitleBar";
import { ConnectionStep } from "./ConnectionStep";
import { LanguagesStep } from "./LanguagesStep";
import { StepIndicator } from "./StepIndicator";
import { TryVoiceStep } from "./TryVoiceStep";
import { WelcomeStep } from "./WelcomeStep";
import { useStepAction } from "./useStepAction";
import "../mode-window/mode-window.css";
import "./onboarding.css";

/** 0: welcome, then the three steps of `STEPS`. */
type Step = 0 | 1 | 2 | 3;

/**
 * First use, in the main window until it is finished or skipped: welcome,
 * languages, connection (with the consent notice), "try my voice". The main
 * window shows the call again as soon as the engine reports it done.
 */
export function Onboarding({ snapshot }: { snapshot: Snapshot }) {
  const [step, setStep] = useState<Step>(0);
  const { error, clear, attempt } = useStepAction();

  // Each new step moves the focus to its title (not on the first screen).
  const heading = useRef<HTMLHeadingElement>(null);
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    heading.current?.focus();
  }, [step]);

  const go = (next: Step) => {
    moved.current = true;
    clear();
    setStep(next);
  };
  const finish = () => attempt(setOnboardingDone(true));

  const common = {
    headingRef: heading,
    attempt,
    alert: error ? <SectionError code={error} onDismiss={clear} /> : null,
  };

  return (
    <div className="win onb">
      <TitleBar variant="simple" brand={step !== 0} />
      {step === 0 ? (
        <WelcomeStep headingRef={heading} onStart={() => go(1)} />
      ) : (
        <div className="onb-corps">
          <StepIndicator current={step} />
          {step === 1 && (
            <LanguagesStep
              {...common}
              settings={snapshot.settings}
              onBack={() => go(0)}
              onNext={() => go(2)}
            />
          )}
          {step === 2 && (
            <ConnectionStep
              {...common}
              snapshot={snapshot}
              onBack={() => go(1)}
              onNext={() => go(3)}
            />
          )}
          {step === 3 && (
            <TryVoiceStep {...common} snapshot={snapshot} onBack={() => go(2)} onFinish={finish} />
          )}
        </div>
      )}
    </div>
  );
}
