# Anyvox

Real-time voice translation for voice calls on Windows, in both directions.

Anyvox sits between your microphone and your call app (Discord, Teams, Zoom, Meet, games):

- **Outgoing**: you speak your language, the other side hears a translated voice.
- **Incoming**: they speak theirs, you hear a translated voice in your headset.

Translation is direct speech-to-speech through the Gemini Live Translate API, with no separate
transcription, translation and text-to-speech steps. You bring your own Gemini API key.

> **Status: early development.** There is no release yet and nothing to install. This README
> describes what is being built.

## How it will work

| Direction | Path |
|---|---|
| Outgoing | Your microphone → Gemini → a virtual microphone selected in your call app |
| Incoming | The audio of your call app → Gemini → your headset |

- Target language chosen independently for each direction, among the 70+ languages of the model.
- Your own voice timbre by default, or one of the prebuilt voices.
- Translation can be switched on and off instantly: in the window, from the tray icon, or with a
  global hotkey. When it is off, your microphone passes through untouched.

## Planned requirements

- Windows 11 (the incoming direction relies on per-application audio capture).
- [VB-Audio Virtual Cable](https://vb-cable.com), installed by you, as the virtual microphone.
  VB-CABLE is donationware by VB-Audio; please consider supporting its author.
- A Gemini API key from Google AI Studio.
- A headset is strongly recommended, to keep the translated voice out of your microphone.

## Expected cost

Anyvox itself is free. Google bills the API usage of your own key.

Rates below are from the Gemini API pricing page as read on 2026-12-11 and may change; always
check the [official pricing](https://aistudio.google.com/docs/pricing).

| Usage | Estimated cost |
|---|---|
| One direction, per minute of continuous speech | about $0.037 |
| One direction, per hour of continuous speech | about $2.21 |
| Both directions, per hour of continuous speech | about $4.42 |

These figures are an upper bound for non-stop speech: audio input is about $0.005 per minute and
translated audio output about $0.032 per minute, and Anyvox stops sending audio during silences.
Real calls should cost less. The app will show the translated time and the estimated cost of the
current session.

### Free tier

The Gemini API has a free tier that works with the same model. Before relying on it, know its
limits:

- Capacity is not guaranteed and is rate limited.
- Data use depends on where you are. According to Google's terms, in the European Economic Area,
  Switzerland and the United Kingdom the paid-service data terms apply to all services, including
  unpaid quota, so your data is not used to train Google's models. Elsewhere, the free tier lets
  Google use your data to improve its products. Check the
  [Gemini API terms](https://aistudio.google.com/docs/terms) for your situation, and do not use
  the free tier for confidential calls.
- Google's terms restrict which services may be offered to users in the European Economic Area,
  Switzerland and the United Kingdom. Read the
  [Gemini API terms](https://aistudio.google.com/docs/terms) for your situation; the paid tier is
  the safe choice.

A step-by-step guide (creating a key, free tier limits, switching to the paid tier) will ship
with the first release, in English and in French.

## Consent and privacy

- Anyvox sends the voice of every participant of the translated direction to Google. Make sure
  the people you talk to know about it and agree, where the law requires it.
- By default the translated voice imitates the timbre of the speaker. Use it responsibly.
- Anyvox does not record audio, and never writes audio, translated text or your API key to its
  logs. The key is stored in the Windows Credential Manager.

## Roadmap

1. Technical spike: prove the Gemini client and measure size, memory and latency.
2. Outgoing direction.
3. Incoming direction.
4. First release: quick toggle, cost counter, settings, English and French interface.
5. Later: installer and auto-update, on-screen subtitles, a virtual audio device of its own, voice
   effects.

## Built with

Rust for the audio core, [Tauri](https://tauri.app) for the desktop shell.

## Development

Requirements: Windows, [rustup](https://rustup.rs) and the Visual Studio C++ build tools. The
Rust version is pinned in `rust-toolchain.toml` and installed by rustup on first use; dependency
versions are locked in `Cargo.lock`.

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Secret scan: CI runs [gitleaks](https://github.com/gitleaks/gitleaks) on every push. To also scan
staged changes locally before each commit, install gitleaks and run
`git config core.hooksPath scripts/hooks`.

| Crate | Role |
|---|---|
| `anyvox-core` | Audio processing, pipeline, session state machine, metrics, engine. No dependency on other Anyvox crates. |
| `anyvox-audio-win` | Windows audio: capture, playback, per-application capture, devices, virtual microphone. |
| `anyvox-gemini` | Gemini Live Translate WebSocket client. |
| `anyvox-store` | Settings, API key in the Windows Credential Manager, usage totals. |
| `anyvox-fake-gemini` | Local server replaying recorded scenarios, for tests at no cost. |
| `anyvox-testkit` | Test doubles and audio helpers. |
| `anyvox-cli` | Headless engine and test tools. |

## License

[MIT](LICENSE)
