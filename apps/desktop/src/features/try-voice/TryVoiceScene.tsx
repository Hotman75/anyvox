import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { IconName } from "../../components/ui/icons";
import type { Snapshot } from "../../ipc/types";
import type { ImpossibleCause } from "../../lib/connection";
import { blockedCause } from "../../lib/viewCauses";

/** What the "try my voice" scene shows. */
export type TryVoiceView =
  | { kind: "ready" }
  | { kind: "listening" }
  | { kind: "translating" }
  | { kind: "playing" }
  | { kind: "blocked"; cause: ImpossibleCause };

/** View of the scene for `snapshot`; a blocked session wins over the phase. */
export function tryVoiceView(snapshot: Snapshot): TryVoiceView {
  if (snapshot.mode !== "tryVoice") return { kind: "ready" };
  const state = snapshot.outbound.state;
  if (state.name === "blocked") return { kind: "blocked", cause: blockedCause(state.blockCause) };
  switch (snapshot.sentence.phase) {
    case "playing":
      return { kind: "playing" };
    case "translating":
      return { kind: "translating" };
    default:
      return { kind: "listening" };
  }
}

const ICONS: Record<Exclude<TryVoiceView["kind"], "ready">, { icon: IconName; tone: string }> = {
  listening: { icon: "mic", tone: "parle" },
  translating: { icon: "wave", tone: "parle" },
  playing: { icon: "head", tone: "ecoute" },
  blocked: { icon: "warn", tone: "bloque" },
};

/** Icon of an active scene (the ready scene shows the speak button instead). */
export function TryVoiceIcon({ view }: { view: Exclude<TryVoiceView, { kind: "ready" }> }) {
  const { icon, tone } = ICONS[view.kind];
  return (
    <span className={`essai-icone ${tone}`} aria-hidden="true">
      <Icon name={icon} />
    </span>
  );
}

interface TryVoiceStatusProps {
  view: TryVoiceView;
  /** Name of the language the sentence is translated into. */
  language: string;
}

/**
 * Status and hint of the scene. The status region stays mounted whatever
 * the view, so screen readers announce each change of its text.
 */
export function TryVoiceStatus({ view, language }: TryVoiceStatusProps) {
  const { t } = useTranslation();
  const [status, hint] =
    view.kind === "blocked"
      ? [t(`causes.${view.cause}.cause`), t(`causes.${view.cause}.hint`)]
      : view.kind === "playing"
        ? [t("tryVoice.playing", { language }), t("tryVoice.playingHint")]
        : [t(`tryVoice.${view.kind}`), t(`tryVoice.${view.kind}Hint`)];
  return (
    <>
      <p className="essai-t" role="status">
        {status}
      </p>
      <p className="essai-s">{hint}</p>
    </>
  );
}
