import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";

interface CableMissingNoteProps {
  /** Opens Settings > Audio, where the cable is set up. */
  onSetUp: () => void;
}

/**
 * The translated voice goes to the virtual cable, which is not installed:
 * said in short, with the way to the audio settings.
 */
export function CableMissingNote({ onSetUp }: CableMissingNoteProps) {
  const { t } = useTranslation();
  return (
    <Note tone="warn" className="cable-missing">
      <p>{t("voice.cableMissing")}</p>
      <button type="button" className="lien" onClick={onSetUp}>
        {t("voice.cableSetUp")}
      </button>
    </Note>
  );
}
