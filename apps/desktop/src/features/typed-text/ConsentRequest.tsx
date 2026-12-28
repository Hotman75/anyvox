import { useEffect, useEffectEvent, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { errorCode } from "../../ipc/errors";
import { setConsentAccepted } from "../../ipc/settings";
import type { ErrorCode } from "../../ipc/types";
import { useEngine } from "../../state/engine";

/**
 * The consent notice, where the translation would be: nothing typed is sent
 * before it is accepted, and the walkthrough that asks for it may be over.
 * Goes on once the engine says it is accepted, here or in another window.
 */
export function ConsentRequest({ onAccepted }: { onAccepted: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const accepted = useEngine((s) => s.snapshot?.settings.consentAccepted ?? false);
  const [refused, setRefused] = useState<ErrorCode | null>(null);
  const goOn = useEffectEvent(onAccepted);
  useEffect(() => {
    if (accepted) goOn();
  }, [accepted]);

  const accept = () => {
    setRefused(null);
    // The setting is already there: only the translation is left to ask.
    if (accepted) onAccepted();
    else setConsentAccepted(true).catch((e: unknown) => setRefused(errorCode(e)));
  };
  return (
    <div className="saisie-accord" role="group" aria-labelledby={id}>
      <p id={id}>{t("typed.consent")}</p>
      <button type="button" className="btn" onClick={accept}>
        {t("typed.accept")}
      </button>
      {refused && (
        <p role="status">{t(`errors.${refused}`, { defaultValue: t("errors.unknown") })}</p>
      )}
    </div>
  );
}
