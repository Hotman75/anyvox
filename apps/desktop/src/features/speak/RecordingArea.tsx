import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { openRecordingFolder } from "../../ipc/recording";
import type { Recording } from "../../ipc/types";
import { formatTimer } from "../../lib/duration";
import { useEngine } from "../../state/engine";
import { RecordingDone } from "./RecordingDone";
import { useRecordingRefresh } from "./useRecordingRefresh";
import "../live-status/live-status.css";
import "./speak.css";

interface RecordingAreaProps {
  recording: Recording;
  onError: (e: unknown) => void;
}

/**
 * The "speak" recording: its duration while it grows, then "Recording
 * ready" until saved or deleted, then where it was saved.
 */
export function RecordingArea({ recording, onError }: RecordingAreaProps) {
  const { t } = useTranslation();
  const reload = useEngine((s) => s.reload);
  const [savedAs, setSavedAs] = useState<string | null>(null);

  useRecordingRefresh(recording.state === "recording");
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
      <RecordingDone durationMs={recording.durationMs} onSaved={setSavedAs} onChanged={reload} />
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
