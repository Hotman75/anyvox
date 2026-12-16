import type { ReactNode, Ref } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { VirtualMic } from "../../ipc/types";
import { CableSetup } from "../cable/CableSetup";
import { CableGuide } from "../settings/CableGuide";
import { StepFooter } from "./StepFooter";

interface CallsStepProps {
  /** Followed live: the step changes as soon as the cable is found. */
  cable: VirtualMic;
  headingRef: Ref<HTMLHeadingElement>;
  /** Error of the last command, shown above the buttons. */
  alert: ReactNode;
  onBack: () => void;
  onFinish: () => void;
}

/**
 * Step 4: the virtual cable calls need. Found: only the choice to make in
 * the call app is left. Missing: how to install it, or "Later" (the same
 * steps stay in Settings > Audio).
 */
export function CallsStep({ cable, headingRef, alert, onBack, onFinish }: CallsStepProps) {
  const { t } = useTranslation();
  const ready = cable.status === "ready";
  const state = ready ? "ready" : "missing";
  return (
    <section className="onb-page" aria-labelledby="onb-calls-title">
      <div className="onb-defile">
        <h2 id="onb-calls-title" ref={headingRef} tabIndex={-1}>
          {t("onboarding.calls.title")}
        </h2>
        <p className="onb-intro">{t("onboarding.calls.intro")}</p>
        <Note tone={ready ? "ok" : "warn"} role="status">
          <p>
            <b>{t(`onboarding.calls.${state}`)}</b> {t(`onboarding.calls.${state}Hint`)}
          </p>
        </Note>
        {!ready && <CableSetup />}
        {cable.status === "ready" && cable.isDefaultMicrophone && (
          <Note tone="warn">
            <p>{t("audio.cableIsDefault")}</p>
          </Note>
        )}
        <CableGuide installed={ready} />
      </div>
      <StepFooter onBack={onBack} alert={alert}>
        <button type="button" className={ready ? "btn" : "btn sec onb-passer"} onClick={onFinish}>
          {t(ready ? "onboarding.actions.finish" : "onboarding.actions.later")}
        </button>
      </StepFooter>
    </section>
  );
}
