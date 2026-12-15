import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { ErrorCode } from "../../ipc/types";

/**
 * Translated error of a settings command, or nothing. Sits at the bottom of
 * its section: brought into view, or a long section would hide it.
 */
export function SectionError({ code, onDismiss }: { code: ErrorCode | null; onDismiss: () => void }) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (code) box.current?.scrollIntoView?.({ block: "nearest" });
  }, [code]);
  if (!code) return null;
  return (
    <div ref={box}>
      <Note tone="err" role="alert" onDismiss={onDismiss}>
        <p>{t(`errors.${code}`, { defaultValue: t("errors.unknown") })}</p>
      </Note>
    </div>
  );
}
