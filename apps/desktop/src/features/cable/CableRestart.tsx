import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

/** The cable is installed, but Windows does not show it yet. */
export function CableRestart({ justInstalled }: { justInstalled: boolean }) {
  const { t } = useTranslation();
  const text = useRef<HTMLParagraphElement>(null);
  // Takes the place of the button just pressed: the keyboard goes on from
  // here, and the text is read out.
  useEffect(() => {
    if (justInstalled) text.current?.focus({ preventScroll: true });
  }, [justInstalled]);
  return (
    <p ref={text} className="cable-setup" role="status" tabIndex={-1}>
      {t("cable.restart")}
    </p>
  );
}
