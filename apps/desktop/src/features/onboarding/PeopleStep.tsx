import { type ReactNode, type Ref, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Snapshot, VoiceOption } from "../../ipc/types";
import { DownloadError } from "../settings/DownloadError";
import { DownloadUnderWay } from "../settings/DownloadUnderWay";
import { installOption } from "../settings/installOption";
import { setVoiceOption, useVoiceOptions } from "../settings/useVoiceOptions";
import { StepFooter } from "./StepFooter";
import type { Attempt } from "./useStepAction";
import { VoiceOptionCard } from "./VoiceOptionCard";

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
 * Step 4: the two ways of telling people apart, explained, to turn on or
 * not. Nothing is chosen beforehand. A download goes on when the step is
 * left: the option turns on by itself at its end.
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
  const { views, ready, downloading } = useVoiceOptions(snapshot);
  const [picked, setPicked] = useState<VoiceOption | null>(null);
  const offered = views.filter((v) => v.offered || v.on);
  const underWay = views.find((v) => v.setup?.progress != null);
  const active = views.find((v) => v.on && v.state.available);
  const chosen = underWay ?? offered.find((v) => v.option === picked) ?? active;
  const failed = chosen?.bytes != null ? chosen.setup?.error : null;
  // Before a choice, what either card would do.
  const downloads = chosen ? chosen.bytes !== null : offered.some((v) => v.bytes !== null);

  const turnOn = () => {
    if (!chosen) return;
    const { option, bytes } = chosen;
    attempt(bytes === null ? setVoiceOption(option, true) : installOption(option));
  };

  return (
    <section className="onb-page" aria-labelledby="onb-people-title">
      <div className="onb-defile" aria-busy={!ready}>
        <h2 id="onb-people-title" ref={headingRef} tabIndex={-1}>
          {t("onboarding.people.title")}
        </h2>
        <p className="onb-intro">{t("onboarding.people.intro")}</p>
        {ready && offered.length > 0 && (
          <div className="cartes-voix" role="radiogroup" aria-labelledby="onb-people-title">
            {offered.map((view) => (
              <VoiceOptionCard
                key={view.option}
                view={view}
                people={snapshot.peopleVoices.length}
                checked={view.option === chosen?.option}
                active={view.option === active?.option}
                disabled={downloading}
                onPick={() => setPicked(view.option)}
              />
            ))}
          </div>
        )}
        {ready && (
          <p className="onb-hint">
            {t(offered.length > 0 ? "onboarding.people.later" : "onboarding.people.none")}
          </p>
        )}
        {failed && <DownloadError code={failed} run={(action) => attempt(action)} />}
        {underWay?.setup?.progress != null && (
          <div className="onb-charge" role="status">
            <DownloadUnderWay option={underWay.option} percent={underWay.setup.progress} />
            <p className="onb-hint">{t("onboarding.people.goesOn")}</p>
          </div>
        )}
        {chosen?.on && !chosen.state.available && chosen.bytes === null && (
          <Note tone="warn" role="status">
            <p>{t("voiceOptions.missing")}</p>
          </Note>
        )}
      </div>
      {ready && offered.length > 0 && !downloading && !(chosen && chosen === active) && (
        <button
          type="button"
          className="btn lg onb-activer"
          disabled={!chosen?.offered}
          onClick={turnOn}
        >
          {t(failed ? "voiceOptions.retry" : downloads ? "voiceOptions.download" : "voiceOptions.turnOn")}
        </button>
      )}
      <StepFooter onBack={onBack} alert={alert}>
        {downloading || active || (ready && offered.length === 0) ? (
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
