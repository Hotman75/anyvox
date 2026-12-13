// PROVISIONAL: local mirror of the `Assembly` of the engine's contract
// (internal/docs/plans/J3-refonte-modes.md, "Contrat"). To be aligned with
// `ipc/types.ts` and the Rust DTOs once the engine publishes `assembly` in
// the snapshot; nothing else should import from here in the meantime but the
// shared mode components (`lib/laneView.ts`, `lib/modeView.ts`).

/** Where the translated voice goes. */
export type VoiceOutput =
  | { kind: "cable" }
  | { kind: "device"; deviceId: string | null }
  | { kind: "memory" };

export type VoicePlayback = "continuous" | "bySentence";

/** When the microphone is closed. */
export type MicClosing = "none" | "whileListenPlays" | "whileOwnOutputPlays";

/** The "voice" lane: microphone to translation. */
export interface VoiceSetup {
  output: VoiceOutput;
  playback: VoicePlayback;
  /** The original voice is passed through (false: muted). */
  originalPassthrough: boolean;
  micClosing: MicClosing;
  alwaysOn: boolean;
}

/** The "listen" lane: one application to translation, in the headphones. */
export interface ListenSetup {
  /** Chosen application; `null` listens to none. */
  app: string | null;
  voiceOver: boolean;
}

/** What a mode runs: each lane is present or not. */
export interface Assembly {
  voice?: VoiceSetup;
  listen?: ListenSetup;
}
