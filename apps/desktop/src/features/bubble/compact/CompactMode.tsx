import { useTranslation } from "react-i18next";
import { Icon } from "../../../components/ui/Icon";
import type { IconName } from "../../../components/ui/icons";
import { setMode } from "../../../ipc/engine";
import { errorCode } from "../../../ipc/errors";
import type { Mode } from "../../../ipc/types";
import { useEngine } from "../../../state/engine";
import { nextMode } from "./compactPair";

const ICONS: Record<Mode, IconName> = {
  call: "phone",
  listen: "head",
  speak: "mic",
  tryVoice: "mic",
};

interface CompactModeProps {
  mode: Mode;
  /** Translation is on: the mode cannot change until it stops. */
  translating: boolean;
}

/** The mode, as its icon: a press goes to the next one. */
export function CompactMode({ mode, translating }: CompactModeProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const next = nextMode(mode);
  const label = t("bubble.compact.mode", {
    mode: t(mode === "tryVoice" ? "modes.speak" : `modes.${mode}`),
  });
  const hint = translating
    ? t("modes.lockedWhileOn")
    : t("bubble.compact.next", { choice: t(`modes.${next}`) });
  return (
    <button
      type="button"
      className="cm"
      // `aria-disabled`, not `disabled`: the hover keeps saying why.
      aria-disabled={translating || undefined}
      aria-label={label}
      title={`${label} · ${hint}`}
      onClick={() => {
        if (!translating) setMode(next).catch((e: unknown) => setError(errorCode(e)));
      }}
    >
      <Icon name={ICONS[mode]} />
    </button>
  );
}
