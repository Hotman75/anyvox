import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Snapshot } from "../../ipc/types";
import { installUpdate, postponeUpdate } from "../../ipc/updates";
import { isUpdating, updateBlock } from "../../lib/updateStatus";
import { useUpdateStatus } from "../../state/updates";
import { UpdateProgress } from "./UpdateProgress";
import "./updates.css";

interface UpdateNoteProps {
  snapshot: Snapshot;
  onError: (error: unknown) => void;
}

/**
 * A newer version, in the main window: installed only when asked, or put
 * off. Never offered while translating; an update already accepted keeps
 * showing where it stands.
 */
export function UpdateNote({ snapshot, onError }: UpdateNoteProps) {
  const { t } = useTranslation();
  const reason = useId();
  const status = useUpdateStatus();
  if (!status || status.stage === "none") return null;
  if (isUpdating(status)) {
    return (
      <Note role="status">
        <UpdateProgress status={status} />
      </Note>
    );
  }
  const block = updateBlock(snapshot);
  if (status.postponed || block === "translation") return null;

  const { error, version } = status;
  return (
    <Note tone={error ? "warn" : "info"} role="status">
      <p>
        <b>{t("updates.available", { version })}</b>
      </p>
      <p id={reason}>
        {block
          ? t(`updates.blocked.${block}`)
          : error
            ? t(`errors.${error}`, { defaultValue: t("errors.unknown") })
            : t("updates.restarts")}
      </p>
      <div className="maj-actions">
        <button
          type="button"
          className="btn sec"
          aria-describedby={reason}
          disabled={block !== null}
          onClick={() => installUpdate().catch(onError)}
        >
          {t(error ? "updates.retry" : "updates.install")}
        </button>
        <button
          type="button"
          className="btn ghost"
          onClick={() => postponeUpdate().catch(onError)}
        >
          {t("updates.later")}
        </button>
      </div>
    </Note>
  );
}
