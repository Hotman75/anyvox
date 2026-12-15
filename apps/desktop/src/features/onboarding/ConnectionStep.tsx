import { type ReactNode, type RefObject, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setConsentAccepted } from "../../ipc/settings";
import type { KeySlot, Snapshot } from "../../ipc/types";
import { ApiKeyAssistant } from "../settings/ApiKeyAssistant";
import { ConsentNotice } from "./ConsentNotice";
import { MISSING_ID, StepFooter } from "./StepFooter";
import type { Attempt } from "./useStepAction";

interface ConnectionStepProps {
  snapshot: Snapshot;
  headingRef: RefObject<HTMLHeadingElement | null>;
  attempt: Attempt;
  /** Error of the last command, shown above the buttons. */
  alert: ReactNode;
  onLater?: () => void;
  onBack: () => void;
  onNext: () => void;
}

/**
 * Step 2: the key assistant (free key by default, paid on demand) until a
 * key is stored, then the notice to tell
 * the people in the call. "Continue" needs both; the consent is saved then.
 */
export function ConnectionStep({
  snapshot,
  headingRef,
  attempt,
  alert,
  onLater,
  onBack,
  onNext,
}: ConnectionStepProps) {
  const { t } = useTranslation();
  const alreadyConsented = snapshot.settings.consentAccepted;
  // A key sent from this step: the assistant stays until "Done".
  const [checking, setChecking] = useState(false);
  const [slot, setSlot] = useState<KeySlot>("free");
  const [accepted, setAccepted] = useState(false);
  const [consent, setConsent] = useState(alreadyConsented);
  const ready = (snapshot.apiKeyPresent && !checking) || accepted;

  // The assistant gives way to the consent: the focus goes to the new title.
  useEffect(() => {
    if (accepted) headingRef.current?.focus();
  }, [accepted, headingRef]);

  let missing: string | null = null;
  if (!ready) missing = t("onboarding.connection.missingKey");
  else if (!consent) missing = t("onboarding.connection.missingConsent");

  const next = () => {
    if (!ready || !consent) return;
    if (alreadyConsented) onNext();
    else attempt(setConsentAccepted(true), onNext);
  };

  return (
    <section className="onb-page" aria-labelledby="onb-connection-title">
      <div className="onb-defile">
        <h2 id="onb-connection-title" ref={headingRef} tabIndex={-1}>
          {t(ready ? "onboarding.connection.readyTitle" : "onboarding.connection.title")}
        </h2>
        {ready ? (
          <>
            <p className="onb-intro">{t("onboarding.connection.readyIntro")}</p>
            <Note tone="ok">
              <p>
                <b>{t("apiKey.accepted")}</b> {t("apiKey.acceptedHint")}
              </p>
            </Note>
            <ConsentNotice checked={consent} onChange={setConsent} />
          </>
        ) : (
          <>
            <ApiKeyAssistant
              hadKey={false}
              chooseSlot
              onStart={() => setChecking(true)}
              onFail={() => setChecking(false)}
              onSlotChange={setSlot}
              onDone={() => {
                setChecking(false);
                setAccepted(true);
              }}
            />
            {slot === "free" && <p className="pied">{t("apiKey.paidLater")}</p>}
          </>
        )}
      </div>
      <StepFooter
        onBack={onBack}
        // Not while a key is checked: leaving would lose its answer.
        onLater={checking ? undefined : onLater}
        missing={checking ? null : missing}
        alert={alert}
      >
        <button
          type="button"
          className="btn"
          disabled={missing !== null}
          aria-describedby={missing && !checking ? MISSING_ID : undefined}
          onClick={next}
        >
          {t("onboarding.actions.next")}
        </button>
      </StepFooter>
    </section>
  );
}
