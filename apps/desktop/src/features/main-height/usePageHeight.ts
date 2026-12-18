import { useEffect } from "react";
import { heightRequest } from "./heightRequest";

/** Room for a page that scrolls by itself, in CSS pixels. */
const PAGE_HEIGHT = 640;

/** Gives the main window a comfortable height while a long page shows. */
export function usePageHeight() {
  useEffect(() => {
    const request = heightRequest();
    request.ask(PAGE_HEIGHT);
    return request.stop;
  }, []);
}
