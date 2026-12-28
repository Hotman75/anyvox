# Translate YouTube videos and Twitch streams live, as a voice

*[En français](translate-videos.fr.md)*

A Japanese developer has just posted an hour-long talk on YouTube, with no subtitles. You start the
video, then Anyvox: the original sound is turned down, and a translated voice speaks over it in your
headphones, a few seconds behind. It is real-time dubbing for YouTube without subtitles, and it works
the same way to translate Twitch stream audio in real time, or any live.

This is the **Listen** mode of Anyvox: a way to translate YouTube video audio live, as a voice, with
subtitles if you want. It translates the sound of one application on your computer, whatever it plays.
It is a young project: expect rough edges.

## What you need

- **Windows 11**, 64-bit.
- **Headphones** or speakers.
- **A Gemini key** from Google, free to start with: see [Your Gemini key](gemini-key.md).

No virtual cable is needed for this mode.

## Steps

1. [Install Anyvox](install.md). You can refuse VB-CABLE if you only want to listen.
2. Start your video, stream or live, in your browser or in its app.
3. In Anyvox, choose the **Listen** mode.
4. Choose the language of the video in **Original audio**, and yours in **Translate to**.
5. Press the round button (**Start translating**), choose the browser or the app playing the video in the list (**Which app to
   translate?**), then press **Start** again. Apps appear once they play sound.
6. The translation plays in your headphones, over the original turned down.

To set how loud the original stays, change **Original volume during the translation** in
Settings > Audio: effects and music stay audible. **Translation volume** sets the translated voice.

## Limits

- **Delay:** the translation arrives a few seconds after the speech.
- **The whole browser:** Windows gives one volume per application, so all the tabs of the browser
  are turned down while the translation plays. Keep only one tab playing sound.
- **Several voices at once:** when people talk over each other, in a debate or a group stream, the
  translation struggles. Sentences may be mixed or missed.
- **Voice:** in your headphones, each person keeps their own timbre by default. When speakers take
  turns, the translation may keep the previous person's timbre for a while. If it sounds wrong,
  choose a voice in Settings > Voice, under **What you hear**.

## FAQ

### Does the video need subtitles?

No. Anyvox translates what it hears, not the subtitles. A video without subtitles, or a live
nobody has subtitled yet, is translated the same way.

### Does it work with Twitch, or a live on another site?

Anyvox translates the sound of an application, not of a site. Whatever plays in your browser or in
an app on Windows can be translated: YouTube, Twitch, a podcast, a course, a conference.

### Is the translation written on screen?

If you want it to be. In Settings > Audio, **What I receive** offers **Voice**, **Voice + text** or
**Text**. The translated sentences show in the text panel of the window (**Show text**, at the top)
or in a **Subtitle band** you place over the video. With **Text**, the translated voice is silent and
the original keeps its volume; the price stays the same.

### How much does it cost?

Anyvox is free, and a free Gemini key is enough to try. Listen sends the sound continuously, pauses
included: with a paid key, Google bills about $2.21 per hour of video, at its prices of 2026-12-15.
Details in [Your Gemini key](gemini-key.md).

### Is the sound of the video sent somewhere?

To Google only, to be translated, and nothing passes through a server of Anyvox. See
[Privacy](privacy.md).

## See also

- [Install Anyvox](install.md)
- [Your Gemini key](gemini-key.md)
- [Help and known issues](help.md)
- [Translate a call](translate-calls.md)
- [Translate the voice chat of your games](translate-game-voice-chat.md)
