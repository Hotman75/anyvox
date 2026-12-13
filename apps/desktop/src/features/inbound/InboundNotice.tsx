import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { InboundIssue } from "../../lib/inbound";

interface InboundNoticeProps {
  issue: InboundIssue;
  /** Opens the audio settings, where the call application is chosen. */
  onOpenAudio: () => void;
}

/**
 * Main window: the other person's voice is not translated, why, and the
 * way to the audio settings. Texts are `inbound.<issue>.{text,action}`.
 */
export function InboundNotice({ issue, onOpenAudio }: InboundNoticeProps) {
  const { t } = useTranslation();
  return (
    <Note tone={issue === "unsupported" ? "warn" : "info"} role="status" className="call-note">
      <p>{t(`inbound.${issue}.text`)}</p>
      <button type="button" className="lien" onClick={onOpenAudio}>
        {t(`inbound.${issue}.action`)}
      </button>
    </Note>
  );
}
