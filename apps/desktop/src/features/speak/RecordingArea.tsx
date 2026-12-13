import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { openRecordingFolder } from "../../ipc/recording";
import type { Recording } from "../../ipc/types";
import { formatTimer } from "../../lib/duration";
import { RecordingDone } from "./RecordingDone";
import "../live-status/live-status.css";
import "./speak.css";

interface RecordingAreaProps {
  recording: Recording;
  onError: (e: unknown) => void;
}

/**
 * The "speak" recording: its duration while it grows, then "Recording
 * ready" until saved or deleted, then where it was saved. The engine
 * announces every change of the recording, so nothing is read again here.
 */
export function RecordingArea({ recording, onError }: RecordingAreaProps) {
  const { t } = useTranslation();
  const [savedAs, setSavedAs] = useState<string | null>(null);

  // A new recording: the previous file is no longer the news.
  useEffect(() => {
    if (recording.state !== "empty") setSavedAs(null);
  }, [recording.state]);

  if (recording.state === "recording") {
    return (
      <div className="reclive">
        <i className="dot" aria-hidden="true" />
        {t("speak.recordingLive", { duration: formatTimer(recording.durationMs) })}
      </div>
    );
  }

  if (recording.state === "ready") {
    return (
      <RecordingDone
        durationMs={recording.durationMs}
        saving={recording.saving}
        onSaved={setSavedAs}
      />
    );
  }

  if (savedAs === null) return null;
  return (
    <Note tone="ok" role="status" onDismiss={() => setSavedAs(null)}>
      <p>
        <b>{t("recording.saved")}</b> {t("recording.savedAs", { name: savedAs })}
      </p>
      <button
        type="button"
        className="btn sec recsaved-open"
        onClick={() => openRecordingFolder().catch(onError)}
      >
        <Icon name="ext" />
        {t("recording.openFolder")}
      </button>
    </Note>
  );
}
