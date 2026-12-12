import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { EngineEvent, Levels } from "./types";

// Channel names set in apps/desktop/src-tauri/src/bridge/mod.rs.
const EVENT_CHANNEL = "engine:event";
const LEVELS_CHANNEL = "engine:levels";

export const onEngineEvent = (handler: (event: EngineEvent) => void): Promise<UnlistenFn> =>
  listen<EngineEvent>(EVENT_CHANNEL, (e) => handler(e.payload));

export const onLevels = (handler: (levels: Levels) => void): Promise<UnlistenFn> =>
  listen<Levels>(LEVELS_CHANNEL, (e) => handler(e.payload));
