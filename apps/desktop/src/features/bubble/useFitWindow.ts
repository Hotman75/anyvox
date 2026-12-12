import { type RefObject, useEffect } from "react";
import { fitWindow } from "../../ipc/window";

/**
 * Keeps the window the size of `content` plus `margin` on each side (room
 * for the shadow drawn by the page, the window itself has none).
 */
export function useFitWindow(content: RefObject<HTMLElement | null>, margin: number): void {
  useEffect(() => {
    const element = content.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    let last = "";
    const fit = () => {
      const r = element.getBoundingClientRect();
      const width = Math.ceil(r.width + 2 * margin);
      const height = Math.ceil(r.height + 2 * margin);
      const size = `${width}x${height}`;
      if (size === last) return;
      last = size;
      void fitWindow(width, height).catch(() => {});
    };
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    fit();
    return () => observer.disconnect();
  }, [content, margin]);
}
