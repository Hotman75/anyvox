import { useTranslation } from "react-i18next";
import type { Direction } from "../../ipc/types";
import { SoundTrace } from "../sound-trace/SoundTrace";

const DIRECTIONS: readonly Direction[] = ["outbound", "inbound"];
/** History shown in the bubble, seconds. */
const BUBBLE_SECONDS = 3;

/**
 * The bubble's sound traces (both directions overlaid: sound sent on top,
 * translation played below). Sound frames are asked for only while it is
 * shown.
 */
export function BubbleWave() {
  const { t } = useTranslation();
  return (
    <SoundTrace
      directions={DIRECTIONS}
      seconds={BUBBLE_SECONDS}
      className="bulle-onde"
      role="img"
      aria-label={t("bubble.activity")}
      data-tauri-drag-region
    />
  );
}
