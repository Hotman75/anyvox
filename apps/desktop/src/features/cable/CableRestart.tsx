import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

interface CableRestartProps {
  justInstalled: boolean;
  /** Without what to check when restarting was not enough. */
  short: boolean;
}

/** The cable is installed, but Windows does not show it yet. */
export function CableRestart({ justInstalled, short }: CableRestartProps) {
  const { t } = useTranslation();
  const text = useRef<HTMLParagraphElement>(null);
  // Takes the place of the button just pressed: the keyboard goes on from
  // here, and the text is read out.
  useEffect(() => {
    if (justInstalled) text.current?.focus({ preventScroll: true });
  }, [justInstalled]);
  return (
    <p ref={text} className="cable-setup" role="status" tabIndex={-1}>
      {t(short ? "cable.restartShort" : "cable.restart")}
    </p>
  );
}
