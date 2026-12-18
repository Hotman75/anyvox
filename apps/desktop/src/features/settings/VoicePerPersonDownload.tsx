import { useTranslation } from "react-i18next";
import type { SeparationSetup } from "../../ipc/types";
import { DownloadError } from "./DownloadError";
import { DownloadUnderWay } from "./DownloadUnderWay";
import { installVoicePerPerson } from "./installVoicePerPerson";
import { Row } from "./Row";
import { useReportError } from "./useReportError";
import { megabytes } from "./voicePerPerson";

interface VoicePerPersonDownloadProps {
  setup: SeparationSetup;
  /** Size of the files. */
  bytes: number;
}

const HINT_ID = "a-voice-per-person-files";

/**
 * The files "One voice per person" needs: what they weigh and whose they
 * are, told before anything is downloaded; then the download, which can be
 * given up.
 */
export function VoicePerPersonDownload({ setup, bytes }: VoicePerPersonDownloadProps) {
  const { t } = useTranslation();
  const { error: refused, run } = useReportError();
  const error = setup.error ?? refused;
  if (setup.progress !== null) return <DownloadUnderWay percent={setup.progress} />;
  return (
    <>
      <Row
        title={t("voicePerPerson.files", { size: megabytes(bytes) })}
        hint={t("voicePerPerson.filesHint")}
        hintId={HINT_ID}
      >
        <button
          type="button"
          className="btn sec"
          aria-describedby={HINT_ID}
          onClick={() => run(installVoicePerPerson())}
        >
          {t(error ? "voicePerPerson.retry" : "voicePerPerson.download")}
        </button>
      </Row>
      {error && <DownloadError code={error} run={run} />}
    </>
  );
}
