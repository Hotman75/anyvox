import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";

interface StartOverConfirmProps {
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * Starting "speak" again drops the recording not saved yet: asked first. The
 * focus starts on keeping it, and the deletion looks like one.
 */
export function StartOverConfirm({ onConfirm, onCancel }: StartOverConfirmProps) {
  const { t } = useTranslation();
  const keep = useRef<HTMLButtonElement>(null);
  return (
    <Dialog title={t("recording.startOverTitle")} onClose={onCancel} initialFocus={keep}>
      <div className="mode-start-over">
        <p>{t("recording.startOver")}</p>
        <div className="actions">
          <button ref={keep} type="button" className="btn sec" onClick={onCancel}>
            {t("recording.keep")}
          </button>
          <button type="button" className="btn danger" onClick={onConfirm}>
            {t("recording.startOverAction")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
