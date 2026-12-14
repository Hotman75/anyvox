import { type RefObject, useEffect, useState } from "react";
import { bubbleRoom } from "../../ipc/window";
import { type PanelPlacement, panelPlacement } from "./panelPlacement";

/**
 * Where the language panel goes once `shown`: asked once per opening, from
 * the room around the bubble and the panel's height (`panel`, measured out
 * of the flow) plus `gap`. `null` while measuring: the panel stays out of
 * the flow and unseen meanwhile, so the window does not grow yet.
 */
export function usePanelPlacement(
  shown: boolean,
  panel: RefObject<HTMLElement | null>,
  gap: number,
): PanelPlacement | null {
  const [placement, setPlacement] = useState<PanelPlacement | null>(null);

  useEffect(() => {
    if (!shown) {
      setPlacement(null);
      return;
    }
    let current = true;
    const place = (room: Awaited<ReturnType<typeof bubbleRoom>> | undefined) => {
      if (!current) return;
      const height = panel.current?.getBoundingClientRect().height ?? 0;
      setPlacement(panelPlacement(room, height + gap));
    };
    Promise.resolve(bubbleRoom())
      .then(place)
      .catch(() => place(null));
    return () => {
      current = false;
    };
  }, [shown, panel, gap]);

  return shown ? placement : null;
}
