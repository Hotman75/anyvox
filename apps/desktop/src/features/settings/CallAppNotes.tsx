import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

interface CallAppNotesProps {
  /** Whether Windows can capture a single application's sound. */
  supported: boolean;
  /** Whether the other person's voice is to be translated. */
  inboundEnabled: boolean;
}

/**
 * Notes under the Call mode settings: the system cannot capture one
 * application (Windows 11 needed), or, when it can, the call application's
 * own volume must stay up: its capture follows the Windows volume mixer.
 */
export function CallAppNotes({ supported, inboundEnabled }: CallAppNotesProps) {
  const { t } = useTranslation();
  if (!supported) {
    return (
      <Note tone="warn">
        <p>{t("audio.appCaptureUnsupported")}</p>
      </Note>
    );
  }
  if (!inboundEnabled) return null;
  return (
    <Note>
      <p>{t("audio.keepAppVolume")}</p>
    </Note>
  );
}
