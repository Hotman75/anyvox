import type { DirectionSnapshot, Snapshot } from "../ipc/types";

const direction = (): DirectionSnapshot => ({
  state: { name: "off", blockCause: null },
  output: "original",
  lastError: null,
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
    tryVoice: { phase: "idle", tooLong: false, maxSentenceSecs: 0 },
    translationEnabled: false,
    translationElapsedMs: 0,
    outbound: direction(),
    inbound: direction(),
    settings: {
      languages: { mine: "fr", theirs: "en" },
      voice: { kind: "reproduced" },
      outboundEnabled: true,
      inboundEnabled: true,
      microphone: null,
      headphones: null,
      callApp: null,
      listenApp: null,
      listenVolume: 25,
      monthlyCapUsdMicros: null,
      currency: null,
      uiLanguage: null,
      recentLanguages: [],
      pillVisible: true,
      speakerMode: false,
      translationVolume: 100,
      hearOwnTranslation: false,
      theme: "system",
      onboardingDone: true,
      consentAccepted: true,
      activeKey: "free",
    },
    devices: {
      capture: [],
      render: [],
      apps: [],
      appCaptureSupported: true,
      virtualMic: { status: "missing" },
    },
    usage: { session: { ...totals }, today: { ...totals }, month: { ...totals } },
    apiKeyPresent: true,
    apiKeys: { free: true, paid: false, active: "free" },
    droppedEvents: 0,
  };
  change(s);
  return s;
}
