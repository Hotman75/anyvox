import { Trans, useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { ErrorCode } from "../../ipc/types";

interface KeyCheckFailureProps {
  code: ErrorCode;
  /** Whether a key was already stored (it is kept). */
  hadKey: boolean;
  onOpenKeyPage: () => void;
}

/** Codes that mean the key was accepted but the vault did not take it. */
const STORE_FAILURES: ErrorCode[] = ["secret_store_unavailable"];

/** Refusals put right on Google's side: title and hint, with a link there. */
const PROJECT_REFUSALS: Partial<Record<ErrorCode, { title: string; hint: string }>> = {
  key_verification_required: {
    title: "apiKey.verification",
    hint: "apiKey.verificationHint",
  },
  billing_stopped: { title: "apiKey.billing", hint: "apiKey.billingHint" },
};

/** Why a pasted key was not saved, and what to do about it. */
export function KeyCheckFailure({ code, hadKey, onOpenKeyPage }: KeyCheckFailureProps) {
  const { t } = useTranslation();
  const general = t(`errors.${code}`, { defaultValue: t("errors.unknown") });
  const project = PROJECT_REFUSALS[code];

  if (STORE_FAILURES.includes(code)) {
    return (
      <Note tone="err" role="alert">
        <p>
          <b>{t("apiKey.storeFailed")}</b>
        </p>
        <p>
          {general}
          {hadKey && ` ${t("apiKey.storeFailedKept")}`}
        </p>
      </Note>
    );
  }
  if (project) {
    return (
      <Note tone="err" role="alert">
        <p>
          <b>{t(project.title)}</b>
        </p>
        <p>
          <Trans
            i18nKey={project.hint}
            components={{
              site: <button type="button" className="lien-ext" onClick={onOpenKeyPage} />,
            }}
          />
        </p>
      </Note>
    );
  }
  if (code === "api_key_rejected") {
    return (
      <Note tone="err" role="alert">
        <p>
          <b>{t("apiKey.rejected")}</b>
        </p>
        <p>{t("apiKey.rejectedHint")}</p>
      </Note>
    );
  }
  return (
    <Note tone="err" role="alert">
      <p>{general}</p>
    </Note>
  );
}
