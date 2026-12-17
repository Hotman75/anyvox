import { useTranslation } from "react-i18next";
import type { LanguagePair, OutputRoute } from "../../ipc/types";
import { ListenLane } from "../speak-wave/ListenLane";
import { SpeakLane } from "../speak-wave/SpeakLane";

interface ModeLanesProps {
  pair: LanguagePair | null;
  /** The voice chain runs (its lane is shown). */
  voice: boolean;
  /** The listening chain runs with an application. */
  listen: boolean;
  /** Where the user's voice goes now. */
  output: OutputRoute;
}

/** Activity of the chains that run: "I speak", "I listen", or both. */
export function ModeLanes({ pair, voice, listen, output }: ModeLanesProps) {
  const { t } = useTranslation();
  if (voice) {
    return (
      <SpeakLane pair={pair} output={output}>
        {listen && <ListenLane pair={pair} />}
      </SpeakLane>
    );
  }
  if (!listen) return null;
  return (
    <div className="lanes" role="group" aria-label={t("call.activity")}>
      <ListenLane pair={pair} alone />
    </div>
  );
}
