import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatUsd, parseUsd } from "../../lib/money";

interface AmountFieldProps {
  /** Saved amount in micro-dollars; `null`: none. */
  value: number | null;
  onCommit: (value: number | null) => void;
  /** What was typed is not an amount; the saved one is shown again. */
  onInvalid: () => void;
  labelledBy: string;
  describedBy?: string;
}

/** Amount in dollars, saved on Enter or when the field is left. */
export function AmountField({
  value,
  onCommit,
  onInvalid,
  labelledBy,
  describedBy,
}: AmountFieldProps) {
  const { t, i18n } = useTranslation();
  const saved = value === null ? "" : formatUsd(value, i18n.language);
  const [draft, setDraft] = useState(saved);
  useEffect(() => setDraft(saved), [saved]);

  const commit = () => {
    if (draft === saved) return;
    const typed = parseUsd(draft);
    // The saved amount stays shown until the engine confirms the new one.
    setDraft(saved);
    if (typed === undefined) onInvalid();
    else if (typed !== value) onCommit(typed);
  };

  return (
    <input
      type="text"
      inputMode="decimal"
      autoComplete="off"
      className="champ montant num"
      placeholder={t("usage.paid.none")}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
      }}
    />
  );
}
