# Help and known issues

*[En français](help.fr.md)*

## Troubleshooting

Others do not hear your translated voice? Start with [Which microphone to choose](choose-microphone.md).

| Problem | What to check |
|---|---|
| The other person hears nothing | While Anyvox translates your voice, the microphone of your call app must be **CABLE Output**. If only the other person is translated, or Anyvox is stopped, it must be your real microphone. If Anyvox says the cable is not installed, restart your computer after installing VB-CABLE. |
| The other person hears your real voice only | Translation is off, or cannot run (key refused, network down…): your microphone then passes through. The main window says why. |
| You do not hear the other person translated | Choose your call app when you start, once it is playing sound. Do not mute it or turn it down in the Windows volume mixer. |
| The call app is not in the list | Applications appear once they play sound: join the call first. |
| The translation comes back to the other person | Use headphones, or turn on **Call without headphones: mute the microphone while the translation plays** in Settings > Audio. |
| "Your key was refused" | Copy the whole key again, then replace it in Settings > Gemini key. |
| "Google wants to verify your key's project first", "Google has stopped your key's project" | The key is good, its project is not ready: see the [key guide](gemini-key.md#when-google-refuses-a-good-key). |
| "Your usage limit is reached" | Wait a minute. If it happens often, see the limits in the [key guide](gemini-key.md#limits-of-the-free-tier). |
| The other person's sentences do not show as text | In Settings > Audio, **What I receive** must be **Voice + text** or **Text**, and the other person must be translated: **Both** or **The other** in a call. |
| You no longer hear the translated voice | **What I receive** may be on **Text**: turn the voice back on with the speaker button of the text panel, or in Settings > Audio. |
| The typed translation is slow to come | With a free key, Google accepts few requests per minute, so Anyvox spaces them out. Press Enter to translate at once. |
| The shortcut does nothing | Another application may use it: choose another one in Settings > General. |

## Known issues

- **First word of a session:** a word can be cut or sound choppy at the very start.
- **Start of a sentence:** Gemini sometimes sends a short piece of a sentence, then a silence of about
  a second, before the rest. Anyvox plays it as it comes rather than delaying every translation.
- **Several people talking at once:** the translation struggles, and may mix or miss sentences.
- **Voice of the translation:** when people speak in turn, it may keep the previous person's timbre
  for a while, for example a woman's voice for a man. Stopping and starting again opens a fresh
  session; you can also choose a voice in Settings > Voice, under **What you hear**.
- **Delay:** the translation arrives a few seconds after the speech.
- **Quick restart:** starting again right after a stop can take about 2 seconds.
- **Listening to a browser:** the sound of all its tabs is lowered while the translation plays.
- **Other virtual cables and mixers:** if one of them is both your Windows default output and the
  microphone of your call, the translation you hear may be sent into the call. Choose your
  headphones in Settings > Audio.

## Anything else?

Open an [issue](https://github.com/Hotman75/anyvox/issues) on GitHub (it is public), or write to
[contact@hotman.fr](mailto:contact@hotman.fr). Say what you were doing, the languages, the
application and the time.

The log `%LOCALAPPDATA%\Anyvox\logs\anyvox.log` can help. It contains no audio, no translated text
and no key; read it before sharing it.
