import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

type Tone = "info" | "warn" | "err" | "ok";

const ICON: Record<Tone, IconName> = { info: "info", warn: "warn", err: "err", ok: "ok" };

interface NoteProps {
  tone?: Tone;
  children: ReactNode;
  className?: string;
  onDismiss?: () => void;
  role?: "note" | "alert" | "status";
}

/** Message band of the mock-ups (`.note`). */
export function Note({ tone = "info", children, className, onDismiss, role = "note" }: NoteProps) {
  const { t } = useTranslation();
  const classes = ["note", tone === "info" ? "" : tone, className ?? ""].filter(Boolean).join(" ");
  return (
    <div className={classes} role={role}>
      <Icon name={ICON[tone]} />
      <div className="note-body">{children}</div>
      {onDismiss && (
        <button type="button" className="dismiss" aria-label={t("common.dismiss")} onClick={onDismiss}>
          <Icon name="x" />
        </button>
      )}
    </div>
  );
}
