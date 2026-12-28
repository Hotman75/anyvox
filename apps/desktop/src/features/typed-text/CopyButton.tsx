import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";

/** How long the button says what came of the copy. */
const SAID_MS = 1_600;

type Outcome = "copied" | "copyFailed";
const ICON = { copy: "copy", copied: "check", copyFailed: "err" } as const;

/** Copies a text, and says for a moment whether it did. */
export function CopyButton({ text }: { text: string }) {
  const { t } = useTranslation();
  const [last, setLast] = useState<{ text: string; outcome: Outcome } | null>(null);
  const shown = last?.text === text ? last.outcome : "copy";

  useEffect(() => {
    if (!last) return;
    const timer = setTimeout(() => setLast(null), SAID_MS);
    return () => clearTimeout(timer);
  }, [last]);

  return (
    <button
      type="button"
      className="copier"
      aria-label={t(`typed.${shown}`)}
      title={t(`typed.${shown}`)}
      onClick={() =>
        navigator.clipboard.writeText(text).then(
          () => setLast({ text, outcome: "copied" }),
          () => setLast({ text, outcome: "copyFailed" }),
        )
      }
    >
      <Icon name={ICON[shown]} />
    </button>
  );
}
