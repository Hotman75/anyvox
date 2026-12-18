import { fitMain } from "../../ipc/window";

/** Before the window shrinks: a message that only flickers does not shake it. */
const SHRINK_DELAY_MS = 400;

export interface HeightRequest {
  /** The content is now `height` CSS pixels high. */
  ask: (height: number) => void;
  stop: () => void;
}

/**
 * Asks Rust for the height of the main window: at once when it grows, a
 * little later when it shrinks.
 */
export function heightRequest(): HeightRequest {
  let wanted: number | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const send = (height: number) => {
    void Promise.resolve(fitMain(height)).catch(() => {});
  };

  return {
    ask: (height) => {
      if (height === wanted) return;
      const shrinks = wanted !== null && height < wanted;
      wanted = height;
      clearTimeout(timer);
      if (shrinks) timer = setTimeout(() => send(height), SHRINK_DELAY_MS);
      else send(height);
    },
    stop: () => clearTimeout(timer),
  };
}
