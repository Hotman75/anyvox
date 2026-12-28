import type { DirectionSnapshot, Snapshot } from "../ipc/types";

const direction = (): DirectionSnapshot => ({
  state: { name: "off", blockCause: null },
  output: "original",
  lastError: null,
  appMissing: false,
  untranslated: false,
  lastLatencyMs: null,
  medianLatencyMs: null,
  playbackBacklogMs: 0,
  droppedTranslation: 0,
  droppedOutgoing: 0,
  sendErrors: 0,
  connection: { quality: "normal", cause: null },
});

const totals = { inputTokens: 0, outputTokens: 0, sentAudioMs: 0, costUsdMicros: 0 };

/**
 * A ready engine: key stored, French to English, translation off, first use
 * done.
 */
export function snapshot(change: (s: Snapshot) => void = () => {}): Snapshot {
  const s: Snapshot = {
    mode: "call",
    assembly: {
      voice: {
        output: { kind: "cable" },
        playback: "continuous",
        original: "pass",
        micClosing: "never",
        alwaysOn: false,
      },
      listen: { app: null, voiceOver: true },
    },
    sentence: { phase: "idle", outcome: "none", tooLong: false, maxSentenceSecs: 0 },
    recording: { state: "empty", durationMs: 0, saving: false },
    translationEnabled: false,
    translationPaused: false,
    translationElapsedMs: 0,
    outbound: direction(),
    inbound: direction(),
    settings: {
      languages: { mine: "fr", theirs: "en" },
      voiceOutbound: { kind: "reproduced" },
      voiceInbound: { kind: "reproduced" },
      callScope: "both",
      microphone: null,
      headphones: null,
      callApp: null,
      listenApp: null,
      originalVolume: 25,
      monthlyCapUsdMicros: null,
      dailyCapUsdMicros: null,
      stopAtCap: true,
      notifySpending: true,
      checkUpdates: true,
      currency: null,
      uiLanguage: null,
      recentLanguages: [],
      favoriteLanguages: [],
      favoriteVoices: [],
      pillVisible: true,
      speakerMode: false,
      translationVolume: 100,
      hearOwnTranslation: false,
      theme: "system",
      onboardingDone: true,
      consentAccepted: true,
      activeKey: "free",
      speakOutput: { kind: "device", deviceId: null },
      speakPlayback: "continuous",
      speakEchoGuard: true,
      recordingFolder: null,
      closeAction: "tray",
      bubbleStyle: "full",
      receivedAs: "voice",
      textPanelOpen: false,
      subtitlesShown: false,
      subtitlesPinned: true,
      subtitlesOwnWords: false,
      startMode: "call",
      toggleShortcut: "Ctrl+Alt+T",
      pauseShortcut: null,
      typedShortcut: null,
      typedPinned: true,
    },
    devices: {
      capture: [],
      render: [],
      apps: [],
      appCaptureSupported: true,
      virtualMic: { status: "missing" },
      inUse: { microphone: null, voiceOutput: null, listenOutput: null },
    },
    usage: {
      session: { ...totals },
      today: { ...totals },
      month: { ...totals },
      peakInputPerMinute: 0,
    },
    savedUsage: "read",
    pricing: { retrieved: "2026-12-15", freeInputTokensPerMinute: 20_000 },
    apiKeyPresent: true,
    apiKeys: { free: true, paid: false, active: "free" },
    droppedEvents: 0,
  };
  change(s);
  return s;
}
