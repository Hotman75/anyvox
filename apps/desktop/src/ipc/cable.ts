import { invoke } from "@tauri-apps/api/core";
import type { CablePresence, CableSetupStatus } from "./types";

/** Whether the virtual cable is installed, and whether Anyvox can do it. */
export const cableSetupStatus = () => invoke<CableSetupStatus>("cable_setup_status");
/**
 * Runs VB-Audio's setup program: Windows asks for permission first. Answers
 * once that program is closed, with where the cable then stands.
 */
export const installCable = () => invoke<CablePresence>("install_cable");
/** Opens VB-Audio's official page in the browser. */
export const openCablePage = () => invoke<void>("open_cable_page");
