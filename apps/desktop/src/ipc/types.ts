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

export type BlockCause =
  | "keyMissing"
  | "keyRejected"
  | "keyVerification"
  | "billingStopped"
  | "quota"
  | "budget"
  | "configuration";

export interface SessionState {
  name: SessionStateName;
  blockCause: BlockCause | null;
}

export type OutputRoute = "translation" | "silence" | "original";

/**
 * Error code (core codes plus the shell's: `invalid_argument`,
 * `engine_stopped`, `browser_unavailable`, `api_key_changed`,
 * `recording_busy`, `folder_unavailable`, and the recording file's
 * `recording_exists`, `recording_access_denied`, `recording_folder_missing`,
 * `recording_disk_full`, `recording_too_long`, `recording_invalid_name`,
 * `recording_write_failed`).
 */
export type ErrorCode = string;

/** Where an update stands; `none`: nothing newer known. */
export type UpdateStage = "none" | "available" | "downloading" | "installing";

/** The update offered (see `UpdateStatusDto`). */
export interface UpdateStatus {
  /** Whether this copy can be updated (put there by the installer). */
  supported: boolean;
  stage: UpdateStage;
  version: string | null;
  /** Percentage downloaded; `null` when unknown or not downloading. */
  progress: number | null;
  /** Put off until the next start, or a newer version. */
  postponed: boolean;
  /** Why the last installation failed. */
  error: ErrorCode | null;
}

/**
 * Where the virtual cable stands; `hidden`: installed, but Windows does not
 * show it yet; `unknown`: Windows could not tell.
 */
export type CablePresence = "ready" | "hidden" | "absent" | "unknown";

/** What can be done about the cable (see `CableSetupDto`). */
export interface CableSetupStatus {
  /** Whether this copy of Anyvox holds VB-Audio's package. */
  shipped: boolean;
  presence: CablePresence;
}

export interface DirectionSnapshot {
  state: SessionState;
  output: OutputRoute;
  lastError: ErrorCode | null;
  /** The application listened to is not found at the moment. */
  appMissing: boolean;
  /** Speech was sent for a while and only silence came back. */
  untranslated: boolean;
  lastLatencyMs: number | null;
  medianLatencyMs: number | null;
  playbackBacklogMs: number;
  droppedTranslation: number;
  droppedOutgoing: number;
  sendErrors: number;
  connection: Connection;
}

/** Connection quality; `cause` is set unless it is normal. */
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

/** Voices a call translates: both, the user's only, or the other side's only. */
export type CallScope = "both" | "mine" | "other";

/** Where the "speak" mode's translation goes; `deviceId: null` follows the Windows default. */
export type SpeakOutput = { kind: "device"; deviceId: string | null } | { kind: "file" };

/** How the "speak" mode plays on a device. */
export type SpeakPlayback = "continuous" | "bySentence";

/** What closing the main window does: keep running in the tray, or quit. */
export type CloseAction = "tray" | "quit";

/** Modes the application can start in. */
export type StartMode = "call" | "listen" | "speak";

export interface Settings {
  languages: LanguagePair | null;
  /** Voice the other side hears. */
  voiceOutbound: Voice;
  /** Voice the user hears. */
  voiceInbound: Voice;
  /** Two people speaking at once are told apart. */
  separateVoices: boolean;
  /** Voice of the second person when they are. */
  voiceSecond: Voice;
  /** Each person heard has a voice of their own. Never with `separateVoices`. */
  voicePerPerson: boolean;
  /** Their voices, in the order they are first heard; `null`: the suggested one. */
  peopleVoices: (Voice | null)[];
  /** Voices a call translates. */
  callScope: CallScope;
  microphone: string | null;
  headphones: string | null;
  callApp: string | null;
  /** Application translated in "listen" mode. */
  listenApp: string | null;
  /**
   * Volume of the original (listened application, other side of a call)
   * while its translation plays, in percent of its own (5 at least).
   */
  originalVolume: number;
  monthlyCapUsdMicros: number | null;
  dailyCapUsdMicros: number | null;
  /** Reaching the monthly cap stops translation (paid key only). */
  stopAtCap: boolean;
  /** A threshold reached shows a Windows notification. */
  notifySpending: boolean;
  /** Looks for updates of the application at start, then once a day. */
  checkUpdates: boolean;
  currency: string | null;
  uiLanguage: string | null;
  recentLanguages: string[];
  /** The user's favourite languages, in their order (no repeats, 50 at most). */
  favoriteLanguages: string[];
  /** Favourite voices of both directions, in the user's order (no repeats, 50 at most). */
  favoriteVoices: string[];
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
  speakOutput: SpeakOutput;
  speakPlayback: SpeakPlayback;
  /** The microphone closes while the "speak" translation plays continuously on a device. */
  speakEchoGuard: boolean;
  /**
   * Name of the folder last used to save a recording (never its full path);
   * `null` until one is saved.
   */
  recordingFolder: string | null;
  /** What closing the main window does. */
  closeAction: CloseAction;
  /** Mode the application starts in. */
  startMode: StartMode;
  /** Global shortcut that switches translation; `null` when disabled. */
  toggleShortcut: string | null;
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

/** A device a chain actually uses, with its name (shows which one the Windows default is). */
export interface UsedDevice {
  id: string;
  name: string;
}

/** Devices the chains of the current mode use; `null` when the chain is absent or its device missing. */
export interface DevicesInUse {
  microphone: UsedDevice | null;
  /** The cable, or a playback device. */
  voiceOutput: UsedDevice | null;
  /** The headphones. */
  listenOutput: UsedDevice | null;
}

export interface Devices {
  capture: Device[];
  render: Device[];
  apps: App[];
  appCaptureSupported: boolean;
  virtualMic: VirtualMic;
  inUse: DevicesInUse;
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
  /** Most input tokens used within a minute today. */
  peakInputPerMinute: number;
}

/** What the interface needs of the dated price list. */
export interface Pricing {
  /** Day the prices were read (`YYYY-MM-DD`). */
  retrieved: string;
  /** Input tokens the free tier accepts per minute. */
  freeInputTokensPerMinute: number;
}

/** Use of the engine; one at a time. */
export type Mode = "call" | "tryVoice" | "listen" | "speak";

/** Where the voice chain plays the translation. */
export type VoiceOutput =
  | { kind: "cable" }
  | { kind: "device"; deviceId: string | null }
  | { kind: "memory" };

export type VoicePlayback = "continuous" | "bySentence";

/** When the microphone is closed to the session. */
export type MicClosing = "never" | "whileListenPlays" | "whileOwnOutputPlays";

/** The voice chain: the microphone to an output. */
export interface VoiceSetup {
  output: VoiceOutput;
  playback: VoicePlayback;
  /** `pass`: the original voice plays until the translation takes over; `mute`: never. */
  original: "pass" | "mute";
  micClosing: MicClosing;
  /** Translates as long as the mode lasts, without the global switch. */
  alwaysOn: boolean;
}

/** The listening chain: one application to the headphones. */
export interface ListenSetup {
  /** Chosen application; `null` listens to none. */
  app: string | null;
  voiceOver: boolean;
}

/** The chains the current mode runs; `null` where it runs none. */
export interface Assembly {
  voice: VoiceSetup | null;
  listen: ListenSetup | null;
}

/** The "speak" recording kept in memory until saved or discarded. */
export interface Recording {
  state: "empty" | "recording" | "ready";
  /** Whole seconds while recording. */
  durationMs: number;
  /** Being written to a file: starting again waits. */
  saving: boolean;
}

/** Outcome of `save_recording`; a failure rejects with an error code instead. */
export type SaveRecordingResult = { outcome: "saved"; fileName: string } | { outcome: "cancelled" };

export type TryVoicePhase = "idle" | "listening" | "translating" | "playing";

/**
 * Sentence-by-sentence playback ("try my voice", or "speak" played sentence
 * by sentence); `tooLong` stays set until the next sentence.
 */
export interface TryVoice {
  phase: TryVoicePhase;
  tooLong: boolean;
  /** Length limit of a sentence, in seconds; 0 outside the mode. */
  maxSentenceSecs: number;
}

/** Sentence-by-sentence playback state (the snapshot's `sentence`). */
export type Sentence = TryVoice;

/**
 * What became of the usage saved by the previous runs: included in the
 * figures, not readable for now, or put aside (counting from zero).
 */
export type SavedUsage = "read" | "unread" | "reset";

/** The two ways of telling several people apart; one at most is on. */
export type VoiceOption = "separateVoices" | "voicePerPerson";

/** Why people are no longer told apart, although asked for. */
export type SeparationFallback = "tooSlow" | "secondSessionRefused" | "unavailable";

/** One way of telling people apart in what the user hears. */
export interface Separation {
  /** Whether this computer has what it needs. */
  available: boolean;
  state: "off" | "preparing" | "on" | "fellBack";
  /** `null` unless it gave up, until translation is next switched on. */
  fallback: SeparationFallback | null;
}

/** The download of what an option needs (see `SeparationSetupDto`). */
export interface SeparationSetup {
  option: VoiceOption;
  /** What there is to download; `null` when nothing is offered. */
  downloadBytes: number | null;
  /** Percentage there while downloading; `null` otherwise. */
  progress: number | null;
  /** Why the last download failed. */
  error: ErrorCode | null;
}

/** Engine state. Holds whether a key is stored, never the key. */
export interface Snapshot {
  mode: Mode;
  /** Chains of the current mode. */
  assembly: Assembly;
  sentence: Sentence;
  recording: Recording;
  translationEnabled: boolean;
  translationElapsedMs: number;
  outbound: DirectionSnapshot;
  inbound: DirectionSnapshot;
  /** Two people speaking at once, each translated. */
  separation: Separation;
  /** A voice for each person. */
  people: Separation;
  /** Voices of the people heard, the suggested ones included. */
  peopleVoices: Voice[];
  settings: Settings;
  devices: Devices;
  usage: Usage;
  savedUsage: SavedUsage;
  pricing: Pricing;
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
  | { type: "savedUsageChanged"; data: SavedUsage }
  | { type: "spendingAlert"; data: { period: "day" | "month" } }
  | { type: "apiKeyPresenceChanged"; data: boolean }
  | { type: "apiKeysChanged"; data: ApiKeys }
  | { type: "keyInUseChanged" }
  | { type: "latencyMeasured"; data: { direction: Direction; latencyMs: number } }
  | { type: "connectionChanged"; data: { direction: Direction; connection: Connection } }
  | { type: "untranslatedChanged"; data: { direction: Direction; untranslated: boolean } }
  | { type: "separationChanged"; data: Separation }
  | { type: "peopleChanged"; data: Separation }
  | { type: "modeChanged"; data: Mode }
  | { type: "tryVoiceChanged"; data: TryVoice }
  | { type: "recordingChanged"; data: Recording };

export interface DirectionLevels {
  inputPeak: number;
  outputPeak: number;
}

export interface Levels {
  outbound: DirectionLevels;
  inbound: DirectionLevels;
}

/**
 * Sound of one direction in consecutive 20 ms windows, sent in batches about
 * 20 times a second while levels are subscribed. Window `firstSeq + i` is the
 * `i`-th entry of every array; a window sent again replaces the former one.
 * Levels are bytes: 0..255 for -60..0 dBFS.
 */
export interface EnvelopeBatch {
  firstSeq: number;
  /** Sound entering the direction (microphone, or the call application). */
  captured: number[];
  /** Sound actually sent to the translation service. */
  sent: number[];
  /** Translation played, after gain. */
  played: number[];
  /** The translation ran dry in this window while a reply was playing. */
  gap: boolean[];
}

/** Payload of the envelope channel: one batch of one direction. */
export interface DirectionEnvelope {
  direction: Direction;
  batch: EnvelopeBatch;
}
