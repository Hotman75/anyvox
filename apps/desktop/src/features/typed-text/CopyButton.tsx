import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

/** How long the button says that the text was copied. */
const COPIED_MS = 1_600;

/** Copies a text, and says so for a moment. */
export function CopyButton({ text }: { text: string }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState<string | null>(null);
  const done = copied === text;

  useEffect(() => {
    if (copied === null) return;
    const timer = setTimeout(() => setCopied(null), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <button
      type="button"
      className="copier"
      aria-label={t(done ? "typed.copied" : "typed.copy")}
      title={t(done ? "typed.copied" : "typed.copy")}
      onClick={() =>
        // Refused by the system: the text stays selectable.
        navigator.clipboard.writeText(text).then(
          () => setCopied(text),
          () => {},
        )
      }
    >
      <Icon name={done ? "check" : "copy"} />
    </button>
  );
}
