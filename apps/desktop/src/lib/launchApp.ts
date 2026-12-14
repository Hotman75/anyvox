import type { App, Snapshot } from "../ipc/types";
import { appNameFromId } from "./appName";

/** Which saved application a start asks for: the call's or the listened one. */
export type LaunchAppRole = "call" | "listen";

/**
 * Whether pressing Start first asks which application to translate: the
 * mode runs the listening chain (a call translating the other person, or
 * "listen") and Windows can capture one application's sound. `null`: the
 * start goes at once.
 */
export function launchAppRole(snapshot: Snapshot): LaunchAppRole | null {
  if (!snapshot.assembly.listen || !snapshot.devices.appCaptureSupported) return null;
  if (snapshot.mode === "call") return "call";
  if (snapshot.mode === "listen") return "listen";
  return null;
}

/** The saved application of `role`; `null` when none was chosen yet. */
export function savedApp(snapshot: Snapshot, role: LaunchAppRole): string | null {
  return role === "call" ? snapshot.settings.callApp : snapshot.settings.listenApp;
}

/** An application offered at start; `silent`: saved, but playing no sound now. */
export interface LaunchChoice extends App {
  silent: boolean;
}

/**
 * Applications offered at start: those playing sound (engine order), and
 * first the saved one, `saved`, when it plays none for now (e.g. the call
 * app before the other person speaks), named after its executable.
 */
export function launchChoices(apps: App[], saved: string | null): LaunchChoice[] {
  const playing = apps.map((app) => ({ ...app, silent: false }));
  if (saved === null || apps.some((a) => a.id === saved)) return playing;
  return [{ id: saved, displayName: appNameFromId(saved), isBrowser: false, silent: true }, ...playing];
}

/**
 * Whether a start may go without the call app: a call translating both
 * voices then translates mine alone, the other person's waiting for the app.
 */
export function canStartWithoutApp(snapshot: Snapshot, role: LaunchAppRole): boolean {
  return role === "call" && snapshot.settings.callScope === "both";
}
