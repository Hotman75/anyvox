import { useTranslation } from "react-i18next";
import type { SeparationSetup, VoiceOption } from "../../ipc/types";
import { DownloadError } from "./DownloadError";
import { DownloadUnderWay } from "./DownloadUnderWay";
import { installOption } from "./installOption";
import { Row } from "./Row";
import { useReportError } from "./useReportError";
import { megabytes } from "./voiceOption";

interface VoiceOptionDownloadProps {
  option: VoiceOption;
  setup: SeparationSetup;
  /** Size of the files. */
  bytes: number;
  /** Another download has to end first. */
  waiting: boolean;
}

/**
 * The files an option needs: what they weigh and whose they are, told
 * before anything is downloaded; then the download, which can be given up.
 */
export function VoiceOptionDownload({ option, setup, bytes, waiting }: VoiceOptionDownloadProps) {
  const { t } = useTranslation();
  const { error: refused, run } = useReportError();
  const error = setup.error ?? refused;
  const hintId = `a-${option}-files`;
  if (setup.progress !== null) return <DownloadUnderWay option={option} percent={setup.progress} />;
  return (
    <>
      <Row
        title={t("voiceOptions.files", { size: megabytes(bytes) })}
        hint={t(`voiceOptions.${option}.filesHint`)}
        hintId={hintId}
      >
        <button
          type="button"
          className="btn sec"
          aria-describedby={hintId}
          disabled={waiting}
          onClick={() => run(installOption(option))}
        >
          {t(error ? "voiceOptions.retry" : "voiceOptions.download")}
        </button>
      </Row>
      {error && <DownloadError code={error} run={run} />}
    </>
  );
}
