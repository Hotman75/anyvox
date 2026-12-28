import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { DirectionEnvelope, EngineEvent, Levels, TextLine } from "./types";

// Channel names set in apps/desktop/src-tauri/src/bridge/mod.rs.
const EVENT_CHANNEL = "engine:event";
const LEVELS_CHANNEL = "engine:levels";
// Sound traces: emitted only to the windows subscribed to levels, and only
// for a direction that hears or plays something.
const ENVELOPE_CHANNEL = "engine:envelope";
// Text of the conversation: emitted to the main window and the subtitle band only.
const TEXT_CHANNEL = "engine:text";

export const onEngineEvent = (handler: (event: EngineEvent) => void): Promise<UnlistenFn> =>
  listen<EngineEvent>(EVENT_CHANNEL, (e) => handler(e.payload));

export const onLevels = (handler: (levels: Levels) => void): Promise<UnlistenFn> =>
  listen<Levels>(LEVELS_CHANNEL, (e) => handler(e.payload));

export const onEnvelope = (handler: (envelope: DirectionEnvelope) => void): Promise<UnlistenFn> =>
  listen<DirectionEnvelope>(ENVELOPE_CHANNEL, (e) => handler(e.payload));

export const onText = (handler: (line: TextLine) => void): Promise<UnlistenFn> =>
  // Without a target, each window would also hear what is sent to the other.
  listen<TextLine>(TEXT_CHANNEL, (e) => handler(e.payload), {
    target: getCurrentWindow().label,
  });
