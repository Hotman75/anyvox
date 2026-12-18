import { type ReactNode, type Ref, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { setMode } from "../../ipc/engine";
import { useSettingsPage } from "../../state/settingsPage";
import type { Snapshot } from "../../ipc/types";
import { TryVoicePanel } from "../try-voice/TryVoicePanel";
import { StepFooter } from "./StepFooter";
import type { Attempt } from "./useStepAction";

interface TryVoiceStepProps {
  snapshot: Snapshot;
  headingRef: Ref<HTMLHeadingElement>;
  attempt: Attempt;
  /** Error of the last command, shown above the buttons. */
  alert: ReactNode;
  onBack: () => void;
  onNext: () => void;
}

/**
 * Step 3: "try my voice", which can be skipped. "Skip" becomes "Continue" once
 * a translated sentence was heard. Leaving the step, whatever the way, or
 * opening the settings over it, switches the engine back to the call mode if
 * a try was asked: nothing goes on listening out of sight.
 */
export function TryVoiceStep({
  snapshot,
  headingRef,
  attempt,
  alert,
  onBack,
  onNext,
}: TryVoiceStepProps) {
  const { t } = useTranslation();
  const requested = useRef(false);
  const [tried, setTried] = useState(false);
  const covered = useSettingsPage((s) => s.page !== null);
  const playing = snapshot.mode === "tryVoice" && snapshot.sentence.phase === "playing";

  useEffect(() => {
    if (playing) setTried(true);
  }, [playing]);

  useEffect(() => {
    const leave = () => {
      if (!requested.current) return;
      requested.current = false;
      void Promise.resolve(setMode("call")).catch(() => {});
    };
    if (covered) leave();
    return leave;
  }, [covered]);

  return (
    <section className="onb-page" aria-labelledby="onb-try-title">
      <div className="onb-defile">
        <h2 id="onb-try-title" ref={headingRef} tabIndex={-1}>
          {t("onboarding.tryVoice.title")}
        </h2>
        <p className="onb-intro">{t("onboarding.tryVoice.intro")}</p>
        <TryVoicePanel
          snapshot={snapshot}
          run={(action) => attempt(action)}
          onSwitch={(mode) => {
            if (mode === "tryVoice") requested.current = true;
          }}
        />
      </div>
      <StepFooter onBack={onBack} alert={alert}>
        {tried ? (
          <button type="button" className="btn" onClick={onNext}>
            {t("onboarding.actions.next")}
          </button>
        ) : (
          <button type="button" className="btn sec onb-passer" onClick={onNext}>
            {t("onboarding.actions.skip")}
          </button>
        )}
      </StepFooter>
    </section>
  );
}
