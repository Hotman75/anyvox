import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";
import { Note } from "../../components/ui/Note";

export interface KeyGuideProps {
  /** Opens Google's key page in the browser (fixed address, Rust side). */
  onOpenKeyPage: () => void;
}

interface GuideContent {
  /** i18n prefix holding `link`, `title` and `steps.<id>.title|text`. */
  prefix: string;
  /** Step ids, in order. */
  steps: readonly string[];
  /** Full i18n keys of the notes under the steps. */
  notes: readonly string[];
}

/**
 * A link that opens a step-by-step guide in a dialog. Shared by the free
 * and the paid key guides; only their texts differ.
 */
export function KeyGuide({
  prefix,
  steps,
  notes,
  onOpenKeyPage,
}: GuideContent & KeyGuideProps) {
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
        {t(`${prefix}.link`)}
      </button>
      {open && (
        <Dialog title={t(`${prefix}.title`)} onClose={() => setOpen(false)}>
          <ol className="tuto">
            {steps.map((s, i) => (
              <li key={s}>
                <b>{i + 1}</b>
                <div>
                  <h3>{t(`${prefix}.steps.${s}.title`)}</h3>
                  <p>
                    <Trans
                      i18nKey={`${prefix}.steps.${s}.text`}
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
            {notes.map((n) => (
              <p key={n}>{t(n)}</p>
            ))}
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
