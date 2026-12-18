import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { openVisualCppPage } from "../../ipc/separation";
import type { ErrorCode } from "../../ipc/types";

const NEEDS_VISUAL_CPP: ErrorCode = "separation_needs_visual_cpp";

interface DownloadErrorProps {
  code: ErrorCode;
  run: (action: Promise<unknown>) => void;
}

/** Why the files could not be had, and where Microsoft's component is. */
export function DownloadError({ code, run }: DownloadErrorProps) {
  const { t } = useTranslation();
  return (
    <Note tone="warn" role="alert">
      <p>{t(`errors.${code}`)}</p>
      {code === NEEDS_VISUAL_CPP && (
        <button type="button" className="lien" onClick={() => run(openVisualCppPage())}>
          {t("voicePerPerson.openVisualCpp")}
        </button>
      )}
    </Note>
  );
}
