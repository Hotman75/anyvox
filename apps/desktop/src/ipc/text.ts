import { invoke } from "@tauri-apps/api/core";
import type { ReceivedAs, TextLine } from "./types";

/** Chooses how the user receives the others. */
export const setReceivedAs = (received: ReceivedAs) =>
  invoke<void>("set_received_as", { received });

/** Shows or hides the text panel. */
export const setTextPanelOpen = (open: boolean) => invoke<void>("set_text_panel_open", { open });

/** Every line of the current translation, oldest first. */
export const textLines = () => invoke<TextLine[]>("text_lines");
