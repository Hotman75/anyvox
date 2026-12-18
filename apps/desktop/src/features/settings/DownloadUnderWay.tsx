import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ProgressLine } from "../../components/ui/ProgressLine";
import { cancelSeparationInstall } from "../../ipc/separation";
import type { VoiceOption } from "../../ipc/types";

/** The download under way. Giving up may wait for a network that is gone. */
export function DownloadUnderWay({ option, percent }: { option: VoiceOption; percent: number }) {
  const { t } = useTranslation();
  const [cancelling, setCancelling] = useState(false);
  const cancel = () => {
    setCancelling(true);
    cancelSeparationInstall(option).catch(() => setCancelling(false));
  };
  return (
    <div className="ligne">
      <ProgressLine
        label={t(cancelling ? "voiceOptions.cancelling" : "voiceOptions.downloading")}
        percent={cancelling ? null : percent}
      />
      <button type="button" className="btn ghost" disabled={cancelling} onClick={cancel}>
        {t("common.cancel")}
      </button>
    </div>
  );
}
