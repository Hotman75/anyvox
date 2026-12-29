# Translate a call in real time: Discord, Teams, Zoom, Meet

*[En français](translate-calls.fr.md)*

You speak French, your friend's new partner only speaks Spanish, and you are on a Discord call
tonight. With Anyvox, you speak French and they hear Spanish; they answer in Spanish and you hear
French in your headphones. Anyvox is a real-time voice translator for Discord calls and other call
apps: a two-way speech to speech translator, on your own computer. **No bot needed**, and the other
person installs nothing.

Anyvox works with the call apps you already use: Discord first, and also Teams,
Zoom, and Meet in your browser. It is a young project: expect rough edges.

## What you need

- **Windows 11**, 64-bit.
- **Headphones**, strongly recommended: they keep the translation out of your microphone.
- **A Gemini key** from Google, free to start with: see [Your Gemini key](gemini-key.md).
- **VB-CABLE**, a virtual audio cable, for the other person to hear your translated voice. The
  Anyvox installer offers to install it. Not needed if you only want to understand the other person.
- A call app that lets you **choose its microphone**: Discord, Teams, Zoom and the browser do.

## Steps

1. [Install Anyvox](install.md), accept VB-CABLE at the end, then restart your computer.
2. Join your call as usual.
3. In the **audio settings of your call app**, choose **CABLE Output** as the microphone. Keep your
   real microphone as the Windows default one.
   Every app step by step: [Which microphone to choose](choose-microphone.md).
4. In Anyvox, choose the **Call** mode, then **My language** and **Other language**.
5. Under **Who is translated?**, choose **Both**: your voice for the other person, and theirs for
   you.
6. Press the round button (**Start translating**), then choose your call app in the list (**Which app to translate?**) and press
   **Start** again. Apps appear once they play sound: join the call first.
7. Speak. The translation arrives within a few seconds.

To stop or start without coming back to the window, use the floating bubble (**Floating mode**), the
tray icon or the shortcut `Ctrl+Alt+T`. `Ctrl+Alt+P` pauses and resumes.

For Meet, or Discord in a browser, the app to choose is your browser. Anyvox hears the whole
browser: keep only the call tab playing sound.

If you only need to understand the other person, choose **The other** instead of **Both**: no cable,
and your real microphone stays the microphone of the call.

## Read the translation, or type a word

- **Read it:** **Show text**, at the top of the window, opens a panel with the translated sentences,
  the other person's and yours. The speaker button of the panel turns the translated voice off and
  on. **Floating subtitles** shows them in a band you place anywhere on the screen;
  a button of the floating bubble does the same.
- **Type it:** when you miss a word, write it under **Translate a word or a sentence**, in the panel,
  and read it in the other language. `Ctrl+Alt+K` opens the same field in a small floating window,
  and `Esc` closes it. What you type goes to Google as you type.

## Limits

- **Delay:** the translation arrives a few seconds after the speech. Leave a short pause before
  answering.
- **One at a time:** when several people talk at once, the translation struggles and may miss
  sentences.
- **Voice:** by default, the other person hears your own voice timbre, and you hear theirs. When
  people speak in turn, the translation may keep the previous person's timbre for a while. Each
  voice can be changed in Settings > Voice.
- **Without headphones,** the translation you hear can go back into your microphone. Turn on
  **Call without headphones: mute the microphone while the translation plays** in Settings > Audio.
- **Tell the people in the call.** Their voice is sent to Google to be translated, and they must
  agree. See [Privacy](privacy.md).

## FAQ

### Can I talk to someone in another language on Discord without a bot?

Yes. Anyvox runs on your computer and hears the sound of the Discord app. Nothing is added to the
server, and nothing passes through a server of Anyvox: the audio goes from your computer to Google.

### Does the other person need Anyvox?

No. In **Both**, your computer does the two directions: the other person hears your translated voice
through your microphone, and you hear theirs in your headphones.

### Why does the other person hear nothing?

While Anyvox translates your voice, the microphone of your call app must be **CABLE Output**. When
Anyvox is stopped, or when only the other person is translated, choose your real microphone again.
More in [Help and known issues](help.md).

### How much does it cost?

Anyvox is free, and you can start with a free Gemini key: its rate is limited. With a paid key,
Google bills about $2.21 per hour of continuous speech in each direction, at its prices of
2026-12-15. In a call, the silence between sentences is mostly not sent. Details in
[Your Gemini key](gemini-key.md).

### Does it work on a phone or a Mac?

No. Anyvox runs on Windows 11 only: calls on your phone are not translated.

## See also

- [Install Anyvox](install.md)
- [Your Gemini key](gemini-key.md)
- [Help and known issues](help.md)
- [Translate a video or a live stream](translate-videos.md)
- [Translate the voice chat of your games](translate-game-voice-chat.md)
