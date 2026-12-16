import { useTranslation } from "react-i18next";
import { Switch } from "../../components/ui/Switch";
import { setCheckUpdates } from "../../ipc/settings";
import { installUpdate } from "../../ipc/updates";
import { isUpdating, type UpdateBlock } from "../../lib/updateStatus";
import { useUpdateStatus } from "../../state/updates";
import { Row } from "../settings/Row";
import { UpdateProgress } from "./UpdateProgress";

interface UpdateRowsProps {
  /** Whether updates are looked for. */
  enabled: boolean;
  /** What keeps Anyvox from closing to update itself now. */
  block: UpdateBlock | null;
  /** Runs a command and shows its failure. */
  run: (action: Promise<unknown>) => void;
}

/**
 * Settings > General: whether updates are looked for, and the version
 * offered, here even once put off in the main window.
 */
export function UpdateRows({ enabled, block, run }: UpdateRowsProps) {
  const { t } = useTranslation();
  const status = useUpdateStatus();
  // A copy not put there by the installer never looks for updates.
  const unsupported = status?.supported === false;
  const offered = status !== null && status.stage !== "none";
  const failure = status?.error
    ? t(`errors.${status.error}`, { defaultValue: t("errors.unknown") })
    : null;
  return (
    <>
      <Row
        id="g-updates"
        title={t("updates.check")}
        hint={t(unsupported ? "updates.unsupported" : "updates.checkHint")}
      >
        <Switch
          labelledBy="g-updates"
          checked={enabled && !unsupported}
          disabled={unsupported}
          onChange={(v) => run(setCheckUpdates(v))}
        />
        {/* Always there, so that a failure is read out when it comes. */}
        <span className="sr-only-text" role="status">
          {failure}
        </span>
      </Row>
      {offered && isUpdating(status) && (
        <div className="ligne">
          <UpdateProgress status={status} />
        </div>
      )}
      {offered && !isUpdating(status) && (
        <Row
          id="g-update"
          title={t("updates.available", { version: status.version })}
          hint={
            block
              ? t(`updates.blocked.${block}`)
              : (failure ?? t("updates.restarts"))
          }
          hintId="g-update-hint"
        >
          <button
            type="button"
            className="btn sec"
            aria-describedby="g-update-hint"
            disabled={block !== null}
            onClick={() => run(installUpdate())}
          >
            {t(status.error ? "updates.retry" : "updates.install")}
          </button>
        </Row>
      )}
    </>
  );
}
