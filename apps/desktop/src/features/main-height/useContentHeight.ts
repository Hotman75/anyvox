import { type RefObject, useEffect } from "react";
import { heightRequest } from "./heightRequest";

/**
 * Keeps the main window as high as what it shows: down to the end of the
 * element `panelId`, the last one of the scrolling `body`, plus the body's
 * bottom padding. `variant`: changes when another body is rendered.
 */
export function useContentHeight(
  body: RefObject<HTMLElement | null>,
  panelId: string,
  variant: boolean,
) {
  useEffect(() => {
    const frame = body.current;
    const panel = document.getElementById(panelId);
    if (!frame || !panel || typeof ResizeObserver === "undefined") return;
    const request = heightRequest();
    const measure = () => {
      const padding = Number.parseFloat(getComputedStyle(frame).paddingBottom) || 0;
      const end = panel.getBoundingClientRect().bottom + frame.scrollTop;
      request.ask(Math.ceil(end + padding));
    };
    const observer = new ResizeObserver(measure);
    observer.observe(panel);
    measure();
    return () => {
      observer.disconnect();
      request.stop();
    };
  }, [body, panelId, variant]);
}
