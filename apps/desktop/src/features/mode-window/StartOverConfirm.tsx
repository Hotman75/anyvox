import { useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";

interface StartOverConfirmProps {
  onConfirm: () => void;
  onCancel: () => void;
}

/** Starting "speak" again drops the recording not saved yet: asked first. */
export function StartOverConfirm({ onConfirm, onCancel }: StartOverConfirmProps) {
  const { t } = useTranslation();
  return (
    <Dialog title={t("recording.title")} onClose={onCancel}>
      <div className="mode-start-over">
        <p>{t("recording.startOver")}</p>
        <div className="actions">
          <button type="button" className="btn sec" onClick={onCancel}>
            {t("recording.keep")}
          </button>
          <button type="button" className="btn" onClick={onConfirm}>
            {t("recording.startOverAction")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
