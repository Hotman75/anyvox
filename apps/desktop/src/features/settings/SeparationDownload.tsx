import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { ProgressLine } from "../../components/ui/ProgressLine";
import { errorCode } from "../../ipc/errors";
import {
  cancelSeparationInstall,
  installSeparation,
  openVisualCppPage,
} from "../../ipc/separation";
import type { ErrorCode, SeparationSetup } from "../../ipc/types";
import { Row } from "./Row";
import { useReportError } from "./useReportError";

const NEEDS_VISUAL_CPP: ErrorCode = "separation_needs_visual_cpp";

/** Pressed twice: the download under way tells the rest. */
const install = () =>
  installSeparation().catch((e: unknown) => {
    if (errorCode(e) !== "separation_busy") throw e;
  });

/** The download under way. Giving up may wait for a network that is gone. */
function UnderWay({ percent }: { percent: number }) {
  const { t } = useTranslation();
  const [cancelling, setCancelling] = useState(false);
  const cancel = () => {
    setCancelling(true);
    cancelSeparationInstall().catch(() => setCancelling(false));
  };
  return (
    <div className="ligne">
      <ProgressLine
        label={t(cancelling ? "separation.cancelling" : "separation.downloading")}
        percent={cancelling ? null : percent}
      />
      <button type="button" className="btn ghost" disabled={cancelling} onClick={cancel}>
        {t("common.cancel")}
      </button>
    </div>
  );
}

interface SeparationDownloadProps {
  setup: SeparationSetup;
  /** Size of the files. */
  bytes: number;
}

/**
 * The files separation needs: what they weigh and whose they are, told
 * before anything is downloaded; then the download, which can be given up.
 */
export function SeparationDownload({ setup, bytes }: SeparationDownloadProps) {
  const { t } = useTranslation();
  const { error: refused, run } = useReportError();
  const error = setup.error ?? refused;
  if (setup.progress !== null) return <UnderWay percent={setup.progress} />;
  return (
    <>
      <Row
        title={t("separation.files", { size: Math.round(bytes / 1_000_000) })}
        hint={t("separation.filesHint")}
        hintId="a-sep-files"
      >
        <button
          type="button"
          className="btn sec"
          aria-describedby="a-sep-files"
          onClick={() => run(install())}
        >
          {t(error ? "separation.retry" : "separation.download")}
        </button>
      </Row>
      {error && (
        <Note tone="warn" role="alert">
          <p>{t(`errors.${error}`)}</p>
          {error === NEEDS_VISUAL_CPP && (
            <button type="button" className="lien" onClick={() => run(openVisualCppPage())}>
              {t("separation.openVisualCpp")}
            </button>
          )}
        </Note>
      )}
    </>
  );
}
