// Mirrors of the Rust DTOs (apps/desktop/src-tauri/src/dto). Keep in sync.

export type Direction = "outbound" | "inbound";

export type SessionStateName =
  | "off"
  | "dormant"
  | "connecting"
  | "streaming"
  | "idle"
  | "renewing"
  | "warm"
  | "backoff"
  | "blocked";

export type BlockCause = "keyMissing" | "keyRejected" | "quota" | "budget" | "configuration";

export interface SessionState {
  name: SessionStateName;
  blockCause: BlockCause | null;
}

export type OutputRoute = "translation" | "silence" | "original";

/**
 * Error code (core codes plus `invalid_argument`, `engine_stopped`,
 * `browser_unavailable` and `api_key_changed`).
 */
export type ErrorCode = string;

export interface DirectionSnapshot {
  state: SessionState;
  output: OutputRoute;
  lastError: ErrorCode | null;
  lastLatencyMs: number | null;
  medianLatencyMs: number | null;
  playbackBacklogMs: number;
  droppedTranslation: number;
  droppedOutgoing: number;
  sendErrors: number;
  connection: Connection;
}

/** Connection quality; `cause` is set only when unavailable. */
export interface Connection {
  quality: "normal" | "weak" | "unavailable";
  cause: string | null;
}

export interface LanguagePair {
  mine: string;
  theirs: string;
}

export type Voice = { kind: "reproduced" } | { kind: "prebuilt"; name: string };

export type Theme = "system" | "light" | "dark";

/** The two places a Gemini key can be stored: Google's free tier or a billed project. */
export type KeySlot = "free" | "paid";

/** Which keys are stored (never the keys), and which one connects. */
export interface ApiKeys {
  free: boolean;
  paid: boolean;
  active: KeySlot;
}

export interface Settings {
  languages: LanguagePair | null;
  voice: Voice;
  outboundEnabled: boolean;
  inboundEnabled: boolean;
  microphone: string | null;
  headphones: string | null;
  callApp: string | null;
  /** Application translated in "listen" mode. */
  listenApp: string | null;
  /** Volume of the listened application while its translation plays, in percent of its own (5 at least). */
  listenVolume: number;
  monthlyCapUsdMicros: number | null;
  currency: string | null;
  uiLanguage: string | null;
  recentLanguages: string[];
  pillVisible: boolean;
  speakerMode: boolean;
  translationVolume: number;
  hearOwnTranslation: boolean;
  theme: Theme;
  /** The first-use walkthrough was finished or skipped. */
  onboardingDone: boolean;
  /** The user accepted to tell the people in a call that their voice is translated. */
  consentAccepted: boolean;
  /** The key used at the next connection. */
  activeKey: KeySlot;
}

export interface Device {
  id: string;
  name: string;
  flow: "capture" | "render";
  kind: "physical" | "virtual";
  isDefault: boolean;
}

export interface App {
  id: string;
  displayName: string;
  /** A web browser: in "listen" mode its whole sound is lowered, every tab included. */
  isBrowser: boolean;
}

export type VirtualMic =
  | { status: "missing" }
  | { status: "ready"; renderDevice: string; isDefaultMicrophone: boolean };

export interface Devices {
  capture: Device[];
  render: Device[];
  apps: App[];
  appCaptureSupported: boolean;
  virtualMic: VirtualMic;
}

export interface UsageTotals {
  inputTokens: number;
  outputTokens: number;
  sentAudioMs: number;
  costUsdMicros: number;
}

export interface Usage {
  session: UsageTotals;
  today: UsageTotals;
  month: UsageTotals;
}

/** Use of the engine; one at a time. */
export type Mode = "call" | "tryVoice" | "listen";

export type TryVoicePhase = "idle" | "listening" | "translating" | "playing";

/** "Try my voice" state; `tooLong` stays set until the next sentence. */
export interface TryVoice {
  phase: TryVoicePhase;
  tooLong: boolean;
  /** Length limit of a sentence, in seconds; 0 outside the mode. */
  maxSentenceSecs: number;
}

/** Engine state. Holds whether a key is stored, never the key. */
export interface Snapshot {
  mode: Mode;
  tryVoice: TryVoice;
  translationEnabled: boolean;
  translationElapsedMs: number;
  outbound: DirectionSnapshot;
  inbound: DirectionSnapshot;
  settings: Settings;
  devices: Devices;
  usage: Usage;
  /** Whether the key in use is stored. */
  apiKeyPresent: boolean;
  apiKeys: ApiKeys;
  droppedEvents: number;
}

export type EngineEvent =
  | { type: "translationEnabledChanged"; data: boolean }
  | { type: "translationElapsed"; data: number }
  | { type: "settingsChanged"; data: Settings }
  | { type: "stateChanged"; data: { direction: Direction; state: SessionState } }
  | { type: "outputRouteChanged"; data: { direction: Direction; output: OutputRoute } }
  | { type: "error"; data: { direction: Direction | null; code: ErrorCode } }
  | { type: "devicesChanged" }
  | { type: "usageChanged"; data: Usage }
  | { type: "apiKeyPresenceChanged"; data: boolean }
  | { type: "apiKeysChanged"; data: ApiKeys }
  | { type: "keyInUseChanged" }
  | { type: "latencyMeasured"; data: { direction: Direction; latencyMs: number } }
  | { type: "connectionChanged"; data: { direction: Direction; connection: Connection } }
  | { type: "modeChanged"; data: Mode }
  | { type: "tryVoiceChanged"; data: TryVoice };

export interface DirectionLevels {
  inputPeak: number;
  outputPeak: number;
}

export interface Levels {
  outbound: DirectionLevels;
  inbound: DirectionLevels;
}
