import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { errorCode } from "../../ipc/errors";
import { discardRecording, saveRecording } from "../../ipc/recording";
import type { ErrorCode } from "../../ipc/types";
import { formatTimer } from "../../lib/duration";
import "./speak.css";

interface RecordingDoneProps {
  durationMs: number;
  /** A "Save as" window is open (here or elsewhere): nothing else meanwhile. */
  saving: boolean;
  /** Saved under `fileName` (the engine has let the recording go). */
  onSaved: (fileName: string) => void;
}

/**
 * "Recording ready": its duration, "Save…" (the system's "Save as" window)
 * and "Delete", which asks first. Cancelling the save or a failed write
 * keeps the recording.
 */
export function RecordingDone({ durationMs, saving, onSaved }: RecordingDoneProps) {
  const { t } = useTranslation();
  const titleId = useId();
  const askId = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<ErrorCode | null>(null);
  const [asking, setAsking] = useState(false);
  const locked = busy || saving;
  const keep = useRef<HTMLButtonElement>(null);
  const discardButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (asking) keep.current?.focus();
  }, [asking]);

  const save = () => {
    setBusy(true);
    setError(null);
    saveRecording()
      .then((result) => {
        if (result.outcome === "saved") onSaved(result.fileName);
      })
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };

  const discard = () => {
    setBusy(true);
    setError(null);
    discardRecording()
      .then(() => setAsking(false))
      .catch((e: unknown) => setError(errorCode(e)))
      .finally(() => setBusy(false));
  };

  const cancelAsk = () => {
    setAsking(false);
    discardButton.current?.focus();
  };

  return (
    <section className="recdone" aria-labelledby={titleId}>
      <div className="recdone-h">
        <Icon name="wave" />
        <div>
          <b id={titleId}>{t("recording.title")}</b>
          <small>{t("recording.duration", { duration: formatTimer(durationMs) })}</small>
        </div>
      </div>
      {asking ? (
        <div
          className="recdone-a"
          role="alertdialog"
          aria-labelledby={askId}
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.stopPropagation();
            cancelAsk();
          }}
        >
          <p className="recdone-ask" id={askId}>
            {t("recording.discardConfirm")}
          </p>
          <button ref={keep} type="button" className="btn sec" onClick={cancelAsk}>
            {t("recording.keep")}
          </button>
          <button type="button" className="btn" disabled={locked} onClick={discard}>
            {t("recording.discardAction")}
          </button>
        </div>
      ) : (
        <div className="recdone-a">
          <button type="button" className="btn" disabled={locked} onClick={save}>
            {t("recording.saveAs")}
          </button>
          <button
            ref={discardButton}
            type="button"
            className="btn sec"
            disabled={locked}
            onClick={() => setAsking(true)}
          >
            <Icon name="trash" />
            {t("recording.discard")}
          </button>
        </div>
      )}
      {error && (
        <Note tone="err" role="alert" onDismiss={() => setError(null)}>
          <p>
            {t(`errors.${error}`, { defaultValue: t("errors.unknown") })} {t("recording.kept")}
          </p>
        </Note>
      )}
    </section>
  );
}
