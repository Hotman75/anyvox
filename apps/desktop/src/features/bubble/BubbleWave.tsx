import { useTranslation } from "react-i18next";
import type { Direction } from "../../ipc/types";
import { GlassThreads } from "../glass-threads/GlassThreads";

const DIRECTIONS: readonly Direction[] = ["outbound", "inbound"];

/**
 * The bubble's glass threads, both directions in one small drawing. Sound
 * frames are asked for only while it is shown.
 */
export function BubbleWave() {
  const { t } = useTranslation();
  return (
    <GlassThreads
      directions={DIRECTIONS}
      className="bulle-onde"
      role="img"
      aria-label={t("bubble.activity")}
      data-tauri-drag-region
    />
  );
}
