import { invoke } from "@tauri-apps/api/core";
import type { ReceivedAs, TextLine, TypedTranslation } from "./types";

/** Chooses how the user receives the others. */
export const setReceivedAs = (received: ReceivedAs) =>
  invoke<void>("set_received_as", { received });

/** Shows or hides the text panel. */
export const setTextPanelOpen = (open: boolean) => invoke<void>("set_text_panel_open", { open });

/** Shows or hides the subtitle band. */
export const setSubtitlesShown = (shown: boolean) =>
  invoke<void>("set_subtitles_shown", { shown });

/** Keeps the subtitle band above the other windows, or not. */
export const setSubtitlesPinned = (pinned: boolean) =>
  invoke<void>("set_subtitles_pinned", { pinned });

/** Also shows what the user says in the subtitle band, or not. */
export const setSubtitlesOwnWords = (shown: boolean) =>
  invoke<void>("set_subtitles_own_words", { shown });

/** Every line of the current translation, oldest first. */
export const textLines = () => invoke<TextLine[]>("text_lines");

/** Keeps the floating typed translation above the other windows, or not. */
export const setTypedPinned = (pinned: boolean) => invoke<void>("set_typed_pinned", { pinned });

/** Translates what the user typed into the other person's language. */
export const translateTypedText = (text: string) =>
  invoke<TypedTranslation>("translate_typed_text", { text });
