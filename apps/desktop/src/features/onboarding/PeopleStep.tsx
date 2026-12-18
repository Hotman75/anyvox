import type { ReactNode, Ref } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setVoicePerPerson } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { DownloadError } from "../settings/DownloadError";
import { DownloadUnderWay } from "../settings/DownloadUnderWay";
import { installVoicePerPerson } from "../settings/installVoicePerPerson";
import { useVoicePerPerson } from "../settings/useVoicePerPerson";
import { StepFooter } from "./StepFooter";
import type { Attempt } from "./useStepAction";
import { VoicePerPersonCard } from "./VoicePerPersonCard";

interface PeopleStepProps {
  snapshot: Snapshot;
  headingRef: Ref<HTMLHeadingElement>;
  attempt: Attempt;
  /** Error of the last command, shown above the buttons. */
  alert: ReactNode;
  onBack: () => void;
  onNext: () => void;
}

/**
 * Step 4: "One voice per person", explained, to turn on or not. A download
 * goes on when the step is left: the option turns on by itself at its end.
 */
export function PeopleStep({
  snapshot,
  headingRef,
  attempt,
  alert,
  onBack,
  onNext,
}: PeopleStepProps) {
  const { t } = useTranslation();
  const { state, on, setup, bytes, offered } = useVoicePerPerson(snapshot);
  const ready = setup !== null;
  const shown = ready && (offered || on);
  const progress = setup?.progress ?? null;
  const active = on && state.available;
  const failed = bytes !== null ? setup?.error : null;

  const turnOn = () => attempt(bytes === null ? setVoicePerPerson(true) : installVoicePerPerson());

  return (
    <section className="onb-page" aria-labelledby="onb-people-title">
      <div className="onb-defile" aria-busy={!ready}>
        <h2 id="onb-people-title" ref={headingRef} tabIndex={-1}>
          {t("onboarding.people.title")}
        </h2>
        <p className="onb-intro">{t("onboarding.people.intro")}</p>
        {shown && (
          <VoicePerPersonCard bytes={bytes} people={snapshot.peopleVoices.length} active={active} />
        )}
        {ready && (
          <p className="onb-hint">
            {t(shown ? "onboarding.people.later" : "onboarding.people.none")}
          </p>
        )}
        {failed && <DownloadError code={failed} run={(action) => attempt(action)} />}
        {progress !== null && (
          <div className="onb-charge" role="status">
            <DownloadUnderWay percent={progress} />
            <p className="onb-hint">{t("onboarding.people.goesOn")}</p>
          </div>
        )}
        {shown && on && !state.available && bytes === null && (
          <Note tone="warn" role="status">
            <p>{t("voicePerPerson.missing")}</p>
          </Note>
        )}
      </div>
      {ready && offered && progress === null && !active && (
        <button type="button" className="btn lg onb-activer" onClick={turnOn}>
          {t(
            failed
              ? "voicePerPerson.retry"
              : bytes !== null
                ? "voicePerPerson.download"
                : "voicePerPerson.turnOn",
          )}
        </button>
      )}
      <StepFooter onBack={onBack} alert={alert}>
        {progress !== null || active || (ready && !offered) ? (
          <button type="button" className="btn" onClick={onNext}>
            {t("onboarding.actions.next")}
          </button>
        ) : (
          <button type="button" className="btn sec onb-passer" onClick={onNext}>
            {t("onboarding.people.notNow")}
          </button>
        )}
      </StepFooter>
    </section>
  );
}
