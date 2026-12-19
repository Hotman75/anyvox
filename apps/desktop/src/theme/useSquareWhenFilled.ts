import { useEffect } from "react";

/** Pixels a maximised window may miss: rounding at 125 or 150 %, and the one
 *  Windows keeps free for a hidden taskbar. */
const SLACK = 2;

/** Whether the window covers the whole work area of its screen. */
function fillsScreen(): boolean {
  return (
    window.innerWidth >= window.screen.availWidth - SLACK &&
    window.innerHeight >= window.screen.availHeight - SLACK
  );
}

/** Square corners while the main window is maximised: round ones would show the
 *  desktop. Beside another window (Windows key and an arrow), they stay round. */
export function useSquareWhenFilled() {
  useEffect(() => {
    const update = () => document.documentElement.classList.toggle("win-filled", fillsScreen());
    update();
    window.addEventListener("resize", update);
    return () => {
      window.removeEventListener("resize", update);
      document.documentElement.classList.remove("win-filled");
    };
  }, []);
}
