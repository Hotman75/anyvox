import { invoke } from "@tauri-apps/api/core";
import type { SaveRecordingResult } from "./types";

/**
 * Opens the native "Save as" dialog (pre-filled name, folder used last or
 * Documents) and writes the stopped recording there. Cancelling or a failed
 * write keeps the recording; the page never sends nor receives a path.
 */
export const saveRecording = () => invoke<SaveRecordingResult>("save_recording");
/** Drops the stopped recording. */
export const discardRecording = () => invoke<void>("discard_recording");
/** Shows the file saved last in Explorer (or the folder used last). */
export const openRecordingFolder = () => invoke<void>("open_recording_folder");
