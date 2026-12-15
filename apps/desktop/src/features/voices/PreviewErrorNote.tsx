import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { ErrorCode } from "../../ipc/types";
import { SectionError } from "../settings/SectionError";

/** Codes that mean something else for a preview than for a session. */
const WORDING: Partial<Record<ErrorCode, "voices.noPreview" | "voices.previewRefused">> = {
  voice_unknown: "voices.noPreview",
  configuration_rejected: "voices.previewRefused",
};

interface PreviewErrorNoteProps {
  code: ErrorCode | null;
  onDismiss: () => void;
}

/** Why a voice could not be heard, or nothing. */
export function PreviewErrorNote({ code, onDismiss }: PreviewErrorNoteProps) {
  const { t } = useTranslation();
  const wording = code && WORDING[code];
  if (!wording) return <SectionError code={code} onDismiss={onDismiss} />;
  return (
    <Note tone="err" role="alert" onDismiss={onDismiss}>
      <p>{t(wording)}</p>
    </Note>
  );
}
