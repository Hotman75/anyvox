import { type RefObject, useEffect, useRef } from "react";

/** Closer than this to the end, the reader follows the conversation. */
const NEAR_PX = 40;

/**
 * Keeps the end of a growing list in view, unless the user scrolled up to
 * read again. `content` changes with what the list shows.
 */
export function useStickToEnd(list: RefObject<HTMLElement | null>, content: unknown) {
  const following = useRef(true);
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    let last = el.scrollTop;
    const onScroll = () => {
      // New lines move the end away without scrolling up: still followed.
      const up = el.scrollTop < last;
      last = el.scrollTop;
      const near = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_PX;
      following.current = near || (following.current && !up);
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => el.removeEventListener("scroll", onScroll);
  }, [list]);
  useEffect(() => {
    const el = list.current;
    // Emptied, the conversation starts over: followed again.
    if (el?.childElementCount === 0) following.current = true;
    if (el && following.current) el.scrollTop = el.scrollHeight;
  }, [list, content]);
}
