# Anyvox

**Live voice translation for any call on your PC. The others install nothing.**

[![A supplier speaks Japanese in a call; Anyvox plays the English translation while they talk](docs/images/demo.gif)](https://youtube.com/shorts/xdBFyj_-9Zg)

*Real Anyvox output, from a synthetic Japanese voice, in a staged call.
[Hear a real one](https://youtube.com/shorts/xdBFyj_-9Zg): a Japanese teacher, real audio, real delay.*

You speak your language, they hear theirs, and the other way round: in Discord, Teams, Zoom, Meet or
the voice chat of your games. Anyvox also translates videos and live streams, as a voice in your
headphones, with subtitles if you want. Free and open source, for Windows 11.

**[Download](https://anyvox.app/download)** · [Website](https://anyvox.app) ·
[Installation guide](docs/install.md) · [Guide en français](docs/install.fr.md)

## Before you start

- **Not instant.** The translation arrives a few seconds after the speech, while the person is still talking.
- **You bring your own Gemini API key**, free to start with. The voices go to Google to be translated.
- **The installer is not signed**, so Windows may show a warning.
- **For others to hear your translated voice**, you need VB-CABLE, a virtual audio cable that the
  installer offers.
- **It is a young project**: expect rough edges.

## The quickest way to try it

Translate a video, without VB-CABLE and without calling anyone:

1. [Install Anyvox](docs/install.md), and refuse VB-CABLE if you like: you can add it later.
2. Paste your [free Gemini key](docs/gemini-key.md).
3. Play a video in a language you don't speak, choose **Listen**, pick your browser, and start.

More in [Translate a video](docs/translate-videos.md), [a call](docs/translate-calls.md) or
[the voice chat of a game](docs/translate-game-voice-chat.md).

## How it works

Anyvox sits between your microphone and your call app:

- **Outgoing**: you speak your language, the other side hears a translated voice.
- **Incoming**: they speak theirs, you hear a translated voice in your headset.

Translation is direct speech-to-speech through the Gemini Live Translate API, with no separate
transcription, translation and text-to-speech steps.

## What it does

| Mode | What is translated | Where you hear it |
|---|---|---|
| **Call** | Your voice and the other person's, or only one of them | They hear you through a virtual microphone; you hear them in your headphones |
| **Listen** | The sound of one application (a video, a stream, a talk) | Your headphones |
| **Speak** | Your voice | Your speakers or headphones, the virtual microphone, or a file |

- A language for each side, among those Gemini Live Translate supports.
- The other person hears your own voice timbre by default, or one of the prebuilt voices.
- In your headphones, each person keeps their own timbre by default, or you choose one of the
  prebuilt voices.
- Translation is switched on and off from the window, the floating bubble, the tray icon, or a
  global shortcut (`Ctrl+Alt+T` by default). When your own voice is translated in a call, your
  real voice passes through while translation is off.
- Pause and resume at once from the same places, or with `Ctrl+Alt+P` by default: the sessions
  are kept for 90 seconds, so translation comes back without waiting.
- In Call and Listen, the translation can also be read: as a voice, as a voice and text, or as text
  only. The sentences show in a panel of the window, or in a subtitle band you place anywhere on
  the screen and show or hide from the floating bubble.
- Forgot a word? Type it, or a whole sentence, and read its translation in the other language,
  during a call or not: in the text panel, or in a small floating window (`Ctrl+Alt+K` by default).
- Interface in English and French, light and dark.

## Requirements

- **Windows 11**, 64-bit. On a Windows that cannot capture the sound of a single application,
  Anyvox only translates your own voice.
- **A Gemini API key** from Google AI Studio, free to create and without a bank card: follow the
  [step-by-step guide](docs/gemini-key.md) ([en français](docs/gemini-key.fr.md)).
- **[VB-CABLE](https://vb-audio.com/Cable/)**, a virtual audio cable, for the other person to hear
  your translated voice. Not needed to translate only the other person, nor for the Listen mode.
  The installer offers to install it.
- **Headphones**, strongly recommended: they keep the translated voice out of your microphone.

## Installation

1. [Download Anyvox](https://anyvox.app/download) from its site, or from the
   [releases](https://github.com/Hotman75/anyvox/releases), and run it. No administrator rights needed.
2. Windows SmartScreen may show "Windows protected your PC", because Anyvox is not signed with a paid
   certificate: the guide explains how to check the file and what to do.
3. Accept the installation of VB-CABLE at the end, then restart your computer when asked.
4. In the audio settings of your **call app**, choose **CABLE Output** as the microphone while Anyvox
   translates your voice: [steps for each app](docs/choose-microphone.md)
   ([en français](docs/choose-microphone.fr.md)).

**Full guide: [Install and try Anyvox](docs/install.md)** ([en français](docs/install.fr.md)).

VB-CABLE is a donationware by [VB-Audio](https://vb-audio.com) (www.vb-cable.com). It is a separate
product, not covered by Anyvox's licence: the installer carries VB-Audio's own package, unchanged,
and removing Anyvox leaves it in place. If you find it useful, please consider supporting its author.

## Cost

Anyvox is free, and you can start with a free Gemini key.

### Free tier

A new key starts on Google's free tier: no bank card, and nothing to pay while its project has no
billing set up. It is enough to try Anyvox. Know its limits before relying on it:

- Its rate is limited and may change. When last read, it was 20,000 input tokens per minute; one
  direction of continuous speech uses about 1,500.
- **Your data:** outside the European Economic Area, Switzerland and the United Kingdom, Google may
  use what is sent on the free tier to improve its products, and human reviewers may read it. In
  those regions, Google states that the data terms of the paid tier apply to all its services.
- **Who may use it:** Google's terms restrict which services may be offered to users in the
  European Economic Area, Switzerland and the United Kingdom. How this applies to someone using
  their own key is not something this project can settle: read the
  [Gemini API terms](https://aistudio.google.com/docs/terms). The paid tier is the safe choice.

For work or confidential conversations, use a paid key.

### Paid tier (optional)

For regular use or higher limits, you can set up billing on your key's project. Google then bills
what your key uses.

Estimates from Google's prices as read on **2026-12-15** ($3.50 per million input audio tokens,
$21.00 per million output audio tokens, 25 tokens per second of audio). Prices change: the
[official page](https://aistudio.google.com/docs/pricing) prevails.

| Continuous speech | Estimated cost |
|---|---|
| One direction, one minute | about $0.037 |
| One direction, one hour | about $2.21 |
| Both directions, one hour | about $4.41 |

In a call, the silence between sentences is mostly not sent, so a real conversation should cost
less. Listen sends the sound of the application continuously, pauses included.

Reading the translation instead of hearing it does not lower the cost: Gemini produces the voice
either way. Typed texts are translated by a text model, billed separately: $0.30 per million input
tokens and $2.50 per million output tokens, as read on 2026-12-28.

The app shows the time translated and, with a paid key, the estimated cost. It can warn you at a
daily or monthly amount, and stop translating at the monthly one. These are estimates: Google's
bill is what counts.

## Consent and privacy

- **Tell the people you talk to.** Anyvox sends the voice of everyone it translates to Google. Make
  sure they know and agree; in many places the law requires it.
- **What you type to be translated also goes to Google**, as you type, without pressing Enter.
- Anyvox does not save the typed texts, nor the sentences shown on screen.
- By default, the translated voice imitates the timbre of the speaker. Use it responsibly.
- Audio is not written to disk unless you ask for a file in Speak. Your key stays in the Windows
  Credential Manager; settings, usage totals and logs stay on your computer.
- The app only contacts Google, for the translation and the voices, and GitHub, for the list of
  languages, the model name and updates. It sends no statistics, and nothing passes through a server
  of Anyvox.

**Full page: [Privacy](docs/privacy.md)** ([en français](docs/privacy.fr.md)). It also covers the site
anyvox.app.

## Troubleshooting

See [Help and known issues](docs/help.md) ([en français](docs/help.fr.md)). For anything else, open an
[issue](https://github.com/Hotman75/anyvox/issues).

## Known issues

The main ones: the translation arrives a few seconds after the speech, struggles when several people
talk at once, and may keep the previous speaker's timbre for a while. Full list:
[known issues](docs/help.md#known-issues).

## Roadmap

Done: both directions, Listen and Speak modes, voices, usage and spending alerts, English and
French interface, installer (with VB-CABLE), updates,
first public version, on-screen subtitles, typed translation. Next: more tests in
real calls. Later ideas: a virtual audio device of its own, voice
effects.

## Built with

Rust for the audio core, [Tauri](https://tauri.app) for the desktop shell.

## Development

To report a bug or propose a change, read [CONTRIBUTING.md](CONTRIBUTING.md) first.

Requirements: Windows, [rustup](https://rustup.rs), the Visual Studio C++ build tools, and Node.js
(version in `apps/desktop/.nvmrc`). The Rust version is pinned in `rust-toolchain.toml` and installed
by rustup on first use; dependency versions are locked in `Cargo.lock` and `package-lock.json`.

The interface, from `apps/desktop` (build it first: the desktop shell embeds it):

```sh
npm ci
npm run build
npm test
npx tauri dev                  # run the app
npx tauri build --no-bundle    # target/release/anyvox-desktop.exe
npx tauri build                # also the installer, in target/release/bundle/nsis
```

To publish, set the version in `Cargo.toml` (then `cargo update --workspace`), wait for the CI to pass
on `main`, and push the tag `vX.Y.Z`: `.github/workflows/release.yml` builds and signs the installer,
then publishes it as a pre-release, which is made public by hand. Run by hand, that workflow publishes nothing.

The Rust workspace, from the root:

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
| `anyvox-recording` | Files of the Speak mode: writes the translated voice. |
| `anyvox-store` | Settings, API key in the Windows Credential Manager, usage totals. |
| `anyvox-fake-gemini` | Local server replaying recorded scenarios, for tests at no cost. |
| `anyvox-testkit` | Test doubles and audio helpers. |
| `anyvox-cli` | Headless engine and test tools. |
| `apps/desktop` | The app: Tauri shell (`src-tauri`) and React interface (`src`). |

## License

[MIT](LICENSE)
