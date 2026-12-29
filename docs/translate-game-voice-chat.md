# Translate game voice chat in real time: talk to foreign teammates

*[En français](translate-game-voice-chat.fr.md)*

You play with a Brazilian teammate who speaks Portuguese, and you only speak English. With Anyvox,
you speak English in your headset and they hear Portuguese; they answer in Portuguese and you hear
English. It is a real-time voice chat translator for PC gaming, in the game's own voice chat or on
Discord while you play. **No bot needed**, and your teammates install nothing.

It is a young project: expect rough edges.

## What you need

- **Windows 11**, 64-bit.
- **A headset**, strongly recommended: it keeps the translation and the game out of your microphone.
- **A Gemini key** from Google, free to start with: see [Your Gemini key](gemini-key.md).
- **VB-CABLE**, a virtual audio cable, for your teammates to hear your translated voice. The Anyvox
  installer offers to install it.
- A game or a voice app that lets you **choose its microphone**: your translated voice reaches your
  teammates through **CABLE Output**, the microphone of the cable.

## Steps

1. [Install Anyvox](install.md), accept VB-CABLE at the end, then restart your computer.
2. Start the game, and join the voice channel: in the game, or on Discord.
3. In the voice settings of the game, or of Discord, choose **CABLE Output** as the microphone. Keep
   your real microphone as the Windows default one.
   Every app step by step: [Which microphone to choose](choose-microphone.md).
4. In Anyvox, choose the **Call** mode, then **My language** and **Other language**.
5. Under **Who is translated?**, choose **Both**.
6. Press the round button (**Start translating**), then choose in the list (**Which app to translate?**) the app where your
   teammates' voices play: Discord, or the game itself. Press **Start** again.
7. Speak. The translation arrives within a few seconds.

Without leaving the game, `Ctrl+Alt+T` starts and stops the translation, and `Ctrl+Alt+P` pauses and
resumes it. `Ctrl+Alt+K` opens a small window to type a word and read its translation. You can change
these shortcuts in Settings > General.

To read your teammates over the game, turn on **Subtitle band** in Settings > Audio, or press the text
button of the floating bubble, and place it on the screen. If the game hides it in full screen, try its borderless window mode.

When you can, use Discord for the voice: Anyvox hears the whole app it translates, and the sound of
Discord holds only voices. In the game itself, music and effects play along with your teammates.

## Limits

- **Delay:** the translation arrives a few seconds after the speech. That is fine to plan, explain
  or chat between rounds, but too slow for very fast callouts in competitive play.
- **One at a time:** when several teammates talk at once, the translation struggles and may miss
  sentences.
- **One other language:** you choose one **Other language**, and your voice is translated into it.
- **Your microphone:** if the game cannot choose its microphone, your teammates cannot hear your
  translated voice. You can still choose **The other** to understand them.
- **Tell your teammates.** Their voice is sent to Google to be translated, and they must agree. See
  [Privacy](privacy.md).

## FAQ

### Do my teammates need Anyvox?

No. In **Both**, your computer does the two directions: they hear your translated voice through
your microphone, and you hear theirs in your headset.

### Do I need a bot on our Discord server?

No bot needed. Anyvox runs on your computer and hears the sound of Discord, or of the game. Nothing
passes through a server of Anyvox: the audio goes from your computer to Google.

### My teammates hear nothing. What should I check?

While Anyvox translates your voice, the microphone of the game or of Discord must be **CABLE
Output**. When Anyvox is stopped, choose your real microphone again. More in
[Help and known issues](help.md).

### How much does it cost?

Anyvox is free, and you can start with a free Gemini key: its rate is limited. With a paid key,
Google bills about $2.21 per hour of continuous speech in each direction, at its prices of
2026-12-15. If you translate the game itself rather than Discord, its music and effects are sent
continuously, which costs more than voices alone. Details in [Your Gemini key](gemini-key.md).

## See also

- [Install Anyvox](install.md)
- [Your Gemini key](gemini-key.md)
- [Help and known issues](help.md)
- [Translate a call](translate-calls.md)
- [Translate a video or a live stream](translate-videos.md)
