import { useEffect, useRef, useState } from "react";
import { setOnboardingDone } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { usePageHeight } from "../main-height/usePageHeight";
import { SectionError } from "../settings/SectionError";
import { TitleBar } from "../title-bar/TitleBar";
import { CallsStep } from "./CallsStep";
import { ConnectionStep } from "./ConnectionStep";
import { LanguagesStep } from "./LanguagesStep";
import { PeopleStep } from "./PeopleStep";
import { StepIndicator } from "./StepIndicator";
import { TryVoiceStep } from "./TryVoiceStep";
import { WelcomeStep } from "./WelcomeStep";
import { canPostpone } from "./postpone";
import { useStepAction } from "./useStepAction";
import "../mode-window/mode-window.css";
import "./onboarding.css";

/** 0: welcome, then the five steps of `STEPS`. */
type Step = 0 | 1 | 2 | 3 | 4 | 5;

interface OnboardingProps {
  snapshot: Snapshot;
  /** Where to open: the welcome screen, or a step when coming back. */
  initialStep?: Step;
  /** "Later": the main window is shown until the next start. */
  onPostpone: () => void;
}

/**
 * First use, in the main window until it is finished or put off: welcome,
 * languages, connection (with the consent notice), "try my voice",
 * telling people apart, the virtual cable for calls. The main window shows the call again as soon as
 * the engine reports it done.
 */
export function Onboarding({ snapshot, initialStep = 0, onPostpone }: OnboardingProps) {
  const [step, setStep] = useState<Step>(initialStep);
  const { error, clear, attempt } = useStepAction();
  usePageHeight();

  // Each new step moves the focus to its title (not the welcome
  // screen when it is the first one shown).
  const heading = useRef<HTMLHeadingElement>(null);
  const moved = useRef(initialStep !== 0);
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

  const later = canPostpone(snapshot) ? onPostpone : undefined;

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
              onLater={later}
              onBack={() => go(0)}
              onNext={() => go(2)}
            />
          )}
          {step === 2 && (
            <ConnectionStep
              {...common}
              snapshot={snapshot}
              onLater={later}
              onBack={() => go(1)}
              onNext={() => go(3)}
            />
          )}
          {step === 3 && (
            <TryVoiceStep
              {...common}
              snapshot={snapshot}
              onBack={() => go(2)}
              onNext={() => go(4)}
            />
          )}
          {step === 4 && (
            <PeopleStep
              {...common}
              snapshot={snapshot}
              onBack={() => go(3)}
              onNext={() => go(5)}
            />
          )}
          {step === 5 && (
            <CallsStep
              headingRef={heading}
              alert={common.alert}
              cable={snapshot.devices.virtualMic}
              onBack={() => go(4)}
              onFinish={finish}
            />
          )}
        </div>
      )}
    </div>
  );
}
