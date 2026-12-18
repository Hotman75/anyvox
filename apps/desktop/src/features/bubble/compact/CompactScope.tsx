import { useTranslation } from "react-i18next";
import { Icon } from "../../../components/ui/Icon";
import { setCallScope } from "../../../ipc/engine";
import { errorCode } from "../../../ipc/errors";
import type { CallScope } from "../../../ipc/types";
import { useEngine } from "../../../state/engine";
import { nextScope } from "./compactPair";

interface CompactScopeProps {
  scope: CallScope;
  /** Windows can capture one application's sound (the other side of a call). */
  appCapture: boolean;
}

/**
 * Who is translated in a call, as the arrow between the languages: one way,
 * or both. A press goes to the next choice, translating or not.
 */
export function CompactScope({ scope, appCapture }: CompactScopeProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const next = nextScope(scope, appCapture);
  const label = `${t("scope.label")} ${t(`bubble.scope.${scope}`)}`;
  const title = [
    label,
    t(`scope.${scope}Hint`),
    next && t("bubble.compact.next", { choice: t(`bubble.scope.${next}`) }),
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <button
      type="button"
      className="cf"
      aria-label={label}
      title={title}
      aria-disabled={next === null || undefined}
      onClick={() => {
        if (next) setCallScope(next).catch((e: unknown) => setError(errorCode(e)));
      }}
    >
      <Icon name={scope === "both" ? "swap" : "arrow"} />
    </button>
  );
}
