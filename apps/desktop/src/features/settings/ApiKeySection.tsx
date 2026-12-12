import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { clearApiKey } from "../../ipc/apiKey";
import { ApiKeyAssistant } from "./ApiKeyAssistant";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

/**
 * Gemini key: only its presence is known here. The key itself is typed,
 * sent to Rust and forgotten; it is never read back.
 */
export function ApiKeySection({ present }: { present: boolean }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  const [replacing, setReplacing] = useState(false);
  // Set once a key is sent: the assistant stays (with "Key accepted") even
  // after the key shows as present, until "Done" or "Cancel".
  const [sent, setSent] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const assistant = !present || replacing || sent;
  const close = () => {
    setReplacing(false);
    setSent(false);
  };

  return (
    <section aria-labelledby="key-title">
      <h1 id="key-title">{t("settings.nav.key")}</h1>
      {assistant ? (
        <ApiKeyAssistant
          hadKey={present}
          onStart={() => setSent(true)}
          onDone={close}
          onCancel={present ? close : undefined}
        />
      ) : (
        <div className="group first">
          <Row
            icon={
              <span className="ico">
                <Icon name="shield" />
              </span>
            }
            title={t("apiKey.stored")}
            hint={t("apiKey.storedHint")}
          />
          <Row title={t("apiKey.replace")} hint={t("apiKey.replaceHint")}>
            <button type="button" className="btn sec" onClick={() => setReplacing(true)}>
              {t("apiKey.replaceAction")}
            </button>
          </Row>
          <Row title={t("apiKey.delete")} hint={t("apiKey.deleteHint")}>
            <button
              type="button"
              className="btn danger"
              onClick={() => {
                if (!confirmDelete) {
                  setConfirmDelete(true);
                  return;
                }
                setConfirmDelete(false);
                run(clearApiKey());
              }}
              onBlur={() => setConfirmDelete(false)}
            >
              <Icon name="trash" />
              {t(confirmDelete ? "apiKey.deleteConfirm" : "apiKey.deleteAction")}
            </button>
          </Row>
        </div>
      )}
      <SectionError code={error} onDismiss={clear} />
      <Note>
        <p>{t("apiKey.privacy")}</p>
      </Note>
    </section>
  );
}
