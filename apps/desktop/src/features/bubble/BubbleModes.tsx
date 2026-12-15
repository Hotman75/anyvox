import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { IconName } from "../../components/ui/icons";
import { setCallScope, setMode } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import type { CallScope } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import type { Mode } from "../mode-tabs/ModeTabs";

const MODES: { value: Mode; icon: IconName }[] = [
  { value: "call", icon: "phone" },
  { value: "listen", icon: "head" },
  { value: "speak", icon: "mic" },
];

const SCOPES: CallScope[] = ["both", "mine", "other"];

interface BubbleModesProps {
  mode: Mode | null;
  scope: CallScope;
  /** Windows can capture one application's sound (the other side of a call). */
  appCapture: boolean;
  /** Translation is on: the mode cannot change until it stops. */
  translating: boolean;
}

/**
 * Mode icons of the bubble, then, in Call mode, who is translated, in
 * words: three buttons rather than a list, which the window would cut. While
 * translating, the other modes are locked (a hover says why) rather than
 * stopping the translation; the scope can change while translating.
 */
export function BubbleModes({ mode, scope, appCapture, translating }: BubbleModesProps) {
  const { t } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const report = (e: unknown) => setError(errorCode(e));
  return (
    <>
      <div className="mini" role="group" aria-label={t("modes.label")}>
        {MODES.map((m) => {
          // `aria-disabled`, not `disabled`: the hover keeps saying why.
          const locked = translating && m.value !== mode;
          return (
            <button
              key={m.value}
              type="button"
              aria-pressed={m.value === mode}
              aria-disabled={locked || undefined}
              aria-label={t(`modes.${m.value}`)}
              title={
                locked
                  ? `${t(`modes.${m.value}`)} · ${t("modes.lockedWhileOn")}`
                  : t(`modes.${m.value}`)
              }
              onClick={() => {
                if (!locked && m.value !== mode) setMode(m.value).catch(report);
              }}
            >
              <Icon name={m.icon} />
            </button>
          );
        })}
      </div>
      {mode === "call" && (
        <div className="mini portees" role="group" aria-label={t("scope.label")}>
          {SCOPES.map((s) => {
            const off = s !== "mine" && !appCapture;
            const text = t(`bubble.scope.${s}`);
            return (
              <button
                key={s}
                type="button"
                aria-pressed={s === scope}
                title={`${text} · ${t(`scope.${s}Hint`)}`}
                disabled={off}
                onClick={() => {
                  if (s !== scope) setCallScope(s).catch(report);
                }}
              >
                {text}
              </button>
            );
          })}
        </div>
      )}
    </>
  );
}
