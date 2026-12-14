/**
 * Acts as Tauri's drag script does in the app: a `mousedown` on an element
 * marked `data-tauri-drag-region` starts moving the window and is stopped
 * there, so no other `mousedown` listener of the page sees it. Returns the
 * function that removes it.
 */
export function stopMouseDownOnDragRegions(): () => void {
  const stop = (e: MouseEvent) => {
    const target = e.target;
    if (target instanceof HTMLElement && target.hasAttribute("data-tauri-drag-region")) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  };
  document.addEventListener("mousedown", stop);
  return () => document.removeEventListener("mousedown", stop);
}
