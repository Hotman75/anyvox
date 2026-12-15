import { type FormEvent, useEffect, useRef, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Segmented } from "../../components/ui/Segmented";
import { openApiKeyPage, verifyAndStoreApiKey } from "../../ipc/apiKey";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode, KeySlot } from "../../ipc/types";
import { KeyHowTo } from "./KeyHowTo";
import { PaidKeyHowTo } from "./PaidKeyHowTo";
import "./settings.css";

type Step = { kind: "idle" } | { kind: "checking" } | { kind: "failed"; code: ErrorCode } | { kind: "ok" };

interface ApiKeyAssistantProps {
  /** Whether a key is already stored (replacing it). */
  hadKey: boolean;
  /** Where the key goes (free by default). */
  slot?: KeySlot;
  /** Lets the user choose the slot first (no key stored yet). */
  chooseSlot?: boolean;
  /** A key was sent: the caller keeps this assistant shown until done. */
  onStart: () => void;
  /** The check or the storing failed: the assistant asks again. */
  onFail?: () => void;
  /** The chosen slot changed (when `chooseSlot`). */
  onSlotChange?: (slot: KeySlot) => void;
  onDone: () => void;
  onCancel?: () => void;
}

/** Codes that mean the key was accepted but the vault did not take it. */
const STORE_FAILURES: ErrorCode[] = ["secret_store_unavailable"];

const STEPS = ["open", "create", "paste"] as const;

/**
 * Paste, check with Google, store. The field is uncontrolled and emptied as
 * soon as the key is sent: the key is never kept in React state.
 */
export function ApiKeyAssistant({
  hadKey,
  slot: initialSlot = "free",
  chooseSlot = false,
  onStart,
  onFail,
  onSlotChange,
  onDone,
  onCancel,
}: ApiKeyAssistantProps) {
  const { t } = useTranslation();
  const field = useRef<HTMLInputElement>(null);
  const [slot, setSlot] = useState<KeySlot>(initialSlot);
  const paid = slot === "paid";
  const [step, setStep] = useState<Step>({ kind: "idle" });
  const [empty, setEmpty] = useState(true);
  // Why Google's key page could not be opened (the browser, not the key).
  const [openError, setOpenError] = useState<ErrorCode | null>(null);
  // One check at a time, and no update once the assistant is gone.
  const inFlight = useRef(false);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const openKeyPage = () => {
    setOpenError(null);
    openApiKeyPage().catch((error: unknown) => {
      if (mounted.current) setOpenError(errorCode(error));
    });
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (inFlight.current) return;
    const input = field.current;
    const key = input?.value.trim() ?? "";
    if (!input || key === "") return;
    input.value = "";
    inFlight.current = true;
    setEmpty(true);
    setStep({ kind: "checking" });
    onStart();
    verifyAndStoreApiKey(slot, key)
      .then(
        (): Step => ({ kind: "ok" }),
        (error: unknown): Step => ({ kind: "failed", code: errorCode(error) }),
      )
      .then((next) => {
        inFlight.current = false;
        if (!mounted.current) return;
        setStep(next);
        if (next.kind === "failed") onFail?.();
      });
  };

  if (step.kind === "ok") {
    return (
      <div className="assistant">
        <Note tone="ok" role="status">
          <p>
            <b>{t("apiKey.accepted")}</b> {t("apiKey.acceptedHint")}
          </p>
        </Note>
        <div className="btns">
          <button type="button" className="btn" onClick={onDone}>
            {t("common.done")}
          </button>
        </div>
      </div>
    );
  }

  const checking = step.kind === "checking";
  return (
    <form className="assistant" onSubmit={submit}>
      {chooseSlot && (
        <div className="choix-cle">
          <span id="api-key-slot" className="lbl">
            {t("apiKey.slotChoice")}
          </span>
          <Segmented<KeySlot>
            role="radiogroup"
            labelledBy="api-key-slot"
            describedBy="api-key-slot-hint"
            className="deux"
            value={slot}
            disabled={checking}
            onChange={(next) => {
              setSlot(next);
              onSlotChange?.(next);
            }}
            options={[
              { value: "free", label: t("apiKey.slots.free") },
              { value: "paid", label: t("apiKey.slots.paid") },
            ]}
          />
          <p className="choix-aide" id="api-key-slot-hint">
            {t(`apiKey.slotHint.${slot}`)}
          </p>
        </div>
      )}
      <p className="intro">
        {t(paid ? "apiKey.introPaid" : "apiKey.intro")}
        {paid ? (
          <PaidKeyHowTo onOpenKeyPage={openKeyPage} />
        ) : (
          <KeyHowTo onOpenKeyPage={openKeyPage} />
        )}
      </p>
      <ol className="etapes">
        {STEPS.map((s, i) => (
          <li key={s}>
            <b>{i + 1}</b>
            <span>
              {s === "open" ? (
                <Trans
                  i18nKey="apiKey.steps.open"
                  components={{
                    site: (
                      <button
                        type="button"
                        className="lien-ext"
                        onClick={openKeyPage}
                      />
                    ),
                  }}
                />
              ) : (
                t(paid && s === "create" ? "apiKey.paidSteps.create" : `apiKey.steps.${s}`)
              )}
            </span>
          </li>
        ))}
      </ol>
      {openError && (
        <Note tone="err" role="alert">
          <p>{t(`errors.${openError}`, { defaultValue: t("errors.unknown") })}</p>
        </Note>
      )}
      <label className="lbl" htmlFor="api-key-field">
        {t("apiKey.field")}
      </label>
      <input
        ref={field}
        id="api-key-field"
        className="champ"
        type="password"
        autoComplete="off"
        spellCheck={false}
        disabled={checking}
        placeholder={t("apiKey.placeholder")}
        onChange={(e) => setEmpty(e.currentTarget.value.trim() === "")}
      />
      {checking && (
        <div className="verif" role="status">
          <i className="spin" />
          {t("apiKey.checking")}
        </div>
      )}
      {step.kind === "failed" &&
        (STORE_FAILURES.includes(step.code) ? (
          <Note tone="err" role="alert">
            <p>
              <b>{t("apiKey.storeFailed")}</b>
            </p>
            <p>
              {t(`errors.${step.code}`, { defaultValue: t("errors.unknown") })}
              {hadKey && ` ${t("apiKey.storeFailedKept")}`}
            </p>
          </Note>
        ) : step.code === "api_key_rejected" ? (
          <Note tone="err" role="alert">
            <p>
              <b>{t("apiKey.rejected")}</b>
            </p>
            <p>{t("apiKey.rejectedHint")}</p>
          </Note>
        ) : (
          <Note tone="err" role="alert">
            <p>{t(`errors.${step.code}`, { defaultValue: t("errors.unknown") })}</p>
          </Note>
        ))}
      <div className="btns">
        <button type="submit" className="btn" disabled={checking || empty}>
          {t("apiKey.verify")}
        </button>
        {onCancel && (
          <button type="button" className="btn sec" disabled={checking} onClick={onCancel}>
            {t("common.cancel")}
          </button>
        )}
      </div>
      {/* The choice of the kind of key already says it for a free one. */}
      {(paid || !chooseSlot) && (
        <p className="pied">{t(paid ? "apiKey.paidNote" : "apiKey.freeTierNote")}</p>
      )}
    </form>
  );
}
