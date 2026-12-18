import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { CableSetup } from "../cable/CableSetup";

interface CableMissingNoteProps {
  /** Opens Settings > Audio, with the steps and the choice of the outputs. */
  onSetUp: () => void;
}

/**
 * The translated voice goes to the virtual cable, which is not installed:
 * said in short, with what installs it and the way to the audio settings.
 */
export function CableMissingNote({ onSetUp }: CableMissingNoteProps) {
  const { t } = useTranslation();
  return (
    <Note tone="warn" className="cable-missing">
      <CableSetup
        lead={<p>{t("voice.cableMissing")}</p>}
        more={
          <button type="button" className="lien" onClick={onSetUp}>
            {t("voice.audioSettings")}
          </button>
        }
      />
    </Note>
  );
}
