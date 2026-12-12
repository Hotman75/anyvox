import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";
import { Note } from "../../components/ui/Note";

/** Steps of Google's key page, in order. Texts live in `apiKey.howTo`. */
const STEPS = ["open", "signIn", "terms", "create", "copy", "paste"] as const;

interface KeyHowToProps {
  /** Opens Google's key page in the browser (fixed address, Rust side). */
  onOpenKeyPage: () => void;
}

/** "How do I get one?": a link that opens a detailed, step-by-step guide. */
export function KeyHowTo({ onOpenKeyPage }: KeyHowToProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  // Closed first: should the browser fail to open, the assistant's message
  // about it must not stay hidden behind the guide.
  const openKeyPage = () => {
    setOpen(false);
    onOpenKeyPage();
  };
  const labels = { field: t("apiKey.field"), verify: t("apiKey.verify") };
  return (
    <>
      <button type="button" className="lien-ext aide-cle" onClick={() => setOpen(true)}>
        {t("apiKey.howTo.link")}
      </button>
      {open && (
        <Dialog title={t("apiKey.howTo.title")} onClose={() => setOpen(false)}>
          <ol className="tuto">
            {STEPS.map((s, i) => (
              <li key={s}>
                <b>{i + 1}</b>
                <div>
                  <h3>{t(`apiKey.howTo.steps.${s}.title`)}</h3>
                  <p>
                    <Trans
                      i18nKey={`apiKey.howTo.steps.${s}.text`}
                      values={labels}
                      components={{
                        site: <button type="button" className="lien-ext" onClick={openKeyPage} />,
                        ui: <b className="ui-label" />,
                        kbd: <kbd />,
                      }}
                    />
                  </p>
                </div>
              </li>
            ))}
          </ol>
          <Note className="tuto-notes">
            <p>{t("apiKey.howTo.free")}</p>
            <p>{t("apiKey.howTo.secret")}</p>
            <p>{t("apiKey.howTo.existingCloud")}</p>
          </Note>
          <div className="btns">
            <button type="button" className="btn" onClick={() => setOpen(false)}>
              {t("apiKey.howTo.close")}
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}
