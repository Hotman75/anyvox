import { type RefObject, useEffect, useState } from "react";
import { fitBubble } from "../../ipc/window";

/**
 * Keeps the window the size of `content` plus `margin` on each side (room
 * for the shadow drawn by the page, the window itself has none).
 *
 * Nothing until `ready`: the first size places a bubble never moved (centred
 * on its width), so it must be the real one, not the empty bubble's.
 *
 * With `anchor` (the bubble, shown under a panel), the window is raised by
 * all of `content` above the anchor, so the anchor stays where it is on
 * screen. Returns whether the window is raised: until it comes back down,
 * the page keeps the bubble at its bottom edge.
 */
export function useFitWindow(
  content: RefObject<HTMLElement | null>,
  margin: number,
  ready: boolean,
  anchor: RefObject<HTMLElement | null> | null = null,
): boolean {
  const [raised, setRaised] = useState(false);

  useEffect(() => {
    const element = content.current;
    if (!ready || !element || typeof ResizeObserver === "undefined") return;
    let last = "";
    const fit = () => {
      const r = element.getBoundingClientRect();
      const width = Math.ceil(r.width + 2 * margin);
      const height = Math.ceil(r.height + 2 * margin);
      const kept = anchor?.current;
      const lift = kept ? Math.max(0, Math.ceil(r.height - kept.getBoundingClientRect().height)) : 0;
      const key = `${width}x${height}+${lift}`;
      if (key === last) return;
      last = key;
      void Promise.resolve(fitBubble(width, height, lift))
        .then(() => setRaised(lift > 0))
        .catch(() => {});
    };
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    fit();
    return () => observer.disconnect();
  }, [content, margin, ready, anchor]);

  return raised;
}
