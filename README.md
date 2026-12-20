# Anyvox

Real-time voice translation for voice calls on Windows, in both directions.

Anyvox sits between your microphone and your call app (Discord, Teams, Zoom, Meet, games):

- **Outgoing**: you speak your language, the other side hears a translated voice.
- **Incoming**: they speak theirs, you hear a translated voice in your headset.

Translation is direct speech-to-speech through the Gemini Live Translate API, with no separate
transcription, translation and text-to-speech steps. You bring your own Gemini API key.

> **Status: early development.** Only pre-releases are published, for testing (see
> [Installation](#installation)); expect rough edges.

## What it does

| Mode | What is translated | Where you hear it |
|---|---|---|
| **Call** | Your voice and the other person's, or only one of them | They hear you through a virtual microphone; you hear them in your headphones |
| **Listen** | The sound of one application (a video, a stream, a talk) | Your headphones |
| **Speak** | Your voice | Your speakers or headphones, the virtual microphone, or a file |

- A language for each side, among those Gemini Live Translate supports.
- The other person hears your own voice timbre by default, or one of the prebuilt voices.
- Translation is switched on and off from the window, the floating bubble, the tray icon, or a
  global shortcut (`Ctrl+Alt+T` by default). When your own voice is translated in a call, your
  real voice passes through while translation is off.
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

*[Guide en français](docs/install.fr.md)*

### 1. Anyvox

1. Open the [releases](https://github.com/Hotman75/anyvox/releases) and, under **Assets** of the
   first one, download `Anyvox_…_x64-setup.exe`.
2. Optional, recommended: check the file. In PowerShell, in the folder of the download, run
   `Get-FileHash Anyvox_*_x64-setup.exe`; the result must match `SHA256SUMS.txt`, next to the
   installer (capital or small letters make no difference).
3. Run it. Anyvox is installed for your Windows account only, without administrator rights.

To remove Anyvox, use **Settings > Apps > Installed apps** in Windows. Your settings and your key
are kept, unless you tick the box that deletes the application data.

**Windows SmartScreen** may show "Windows protected your PC", because Anyvox is not signed with a
paid certificate. If you downloaded it from this repository and the SHA-256 matches, click
**More info**, then **Run anyway**. Otherwise, do not run it.

### 2. VB-CABLE

1. At the end of a first installation, Anyvox installs it for you if it is missing: accept Windows'
   permission request, then restart your computer when asked. If you refused, the **Install VB-CABLE** button
   in Settings > Audio does the same.
2. If that fails: download it from
   [vb-audio.com/Cable](https://vb-audio.com/Cable/), extract the whole archive, run the setup
   program as administrator, then restart your computer.
3. In the audio settings of your **call app**, choose **CABLE Output** as the microphone. Keep your
   real microphone as the Windows default one. The cable carries sound only while Anyvox translates
   your voice: choose your real microphone again for calls without Anyvox, in Listen, or when only
   the other person is translated.

VB-CABLE is a donationware by [VB-Audio](https://vb-audio.com) (www.vb-cable.com). It is a separate
product, not covered by Anyvox's licence: the installer carries VB-Audio's own package, unchanged,
and removing Anyvox leaves it in place. If you find it useful, please consider supporting its author.

### 3. First start

Anyvox asks for your languages and your key, then lets you hear your translated voice before your
first call.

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

The app shows the time translated and, with a paid key, the estimated cost. It can warn you at a
daily or monthly amount, and stop translating at the monthly one. These are estimates: Google's
bill is what counts.

## Consent and privacy

- **Tell the people you talk to.** Anyvox sends the voice of everyone it translates to Google. Make
  sure they know and agree; in many places the law requires it.
- By default, the translated voice imitates the timbre of the speaker. Use it responsibly.
- **Audio** is not written to disk, with one exception you ask for: in Speak, with the file output,
  the translated voice is kept (60 minutes at most) for you to save or delete.
- **Your key** is stored in the Windows Credential Manager, never in a file, and is only used to
  talk to Google.
- **Settings, usage totals and logs** stay on your computer, in `%LOCALAPPDATA%\Anyvox`. Logs never
  contain audio, translated text or your key.
- **Connections:** Google, for the translation and the voices; and GitHub, to fetch the
  current list of languages and the model name from this repository: at each start, every 12 hours
  for the model name while the app runs, and when Google refuses the model. Once installed, Anyvox
  also looks there for a newer version, at start then every day (every hour while GitHub cannot be
  reached): turn it off in Settings > General. Nothing is installed unless you ask. GitHub sees
  your IP address, as for any download. Anyvox has no server and collects no statistics.

## Troubleshooting

| Problem | What to check |
|---|---|
| The other person hears nothing | While Anyvox translates your voice, the microphone of your call app must be **CABLE Output**. If only the other person is translated, or Anyvox is stopped, it must be your real microphone. If Anyvox says the cable is not installed, restart your computer after installing VB-CABLE. |
| The other person hears your real voice only | Translation is off, or cannot run (key refused, network down…): your microphone then passes through. The main window says why. |
| You do not hear the other person translated | Choose your call app when you start, once it is playing sound. Do not mute it or turn it down in the Windows volume mixer. |
| The call app is not in the list | Applications appear once they play sound: join the call first. |
| The translation comes back to the other person | Use headphones, or turn on **Call without headphones: mute the microphone while the translation plays** in Settings > Audio. |
| "Your key was refused" | Copy the whole key again, then replace it in Settings > Gemini key. |
| "Google wants to verify your key's project first", "Google has stopped your key's project" | The key is good, its project is not ready: see the [key guide](docs/gemini-key.md#when-google-refuses-a-good-key). |
| "Your usage limit is reached" | Wait a minute. If it happens often, see the limits in the [key guide](docs/gemini-key.md#limits-of-the-free-tier). |
| The shortcut does nothing | Another application may use it: choose another one in Settings > General. |
| Anything else | Open an [issue](https://github.com/Hotman75/anyvox/issues). The log is `%LOCALAPPDATA%\Anyvox\logs\anyvox.log`; read it before sharing it. |

## Known issues

- **First word of a session:** a word can be cut or sound choppy at the very start.
- **Several people talking at once:** the translation struggles, and may mix or miss sentences.
- **Voice of the translation:** when people speak in turn, it may keep the previous person's timbre
  for a while, for example a woman's voice for a man. Stopping and starting again opens a fresh
  session.
- **Delay:** the translation arrives a few seconds after the speech.
- **Quick restart:** starting again right after a stop can take about 2 seconds.
- **Listening to a browser:** the sound of all its tabs is lowered while the translation plays.
- **Other virtual cables and mixers:** if one of them is both your Windows default output and the
  microphone of your call, the translation you hear may be sent into the call. Choose your
  headphones in Settings > Audio.

## Roadmap

Done: both directions, Listen and Speak modes, voices, usage and spending alerts, English and
French interface, installer (with VB-CABLE), updates. Next: tests in real calls,
then a first public version. Later ideas: on-screen subtitles, a virtual audio device of its own, voice
effects.

## Built with

Rust for the audio core, [Tauri](https://tauri.app) for the desktop shell.

## Development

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
then publishes it as a pre-release. Run by hand, that workflow publishes nothing.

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
