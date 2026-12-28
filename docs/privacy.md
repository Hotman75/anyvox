# Privacy

*[En français](privacy.fr.md)*

Updated on 28 December 2026. Anyvox and this site are published by Hotman:
[contact@hotman.fr](mailto:contact@hotman.fr).

**In short:** the voices and the typed texts Anyvox translates go from your computer to Google, with your
own key. They never pass through the author of Anyvox, and the app sends no statistics.

## The app

### What is sent to Google

- **The voice of everyone it translates**: yours, the other person's, or the sound of the application
  you listen to, depending on the mode. Google sends back the translated voice, and the text of what was
  said and of its translation.
- **The languages and the voice you choose** and, when you listen to a voice, a sample sentence
  supplied with Anyvox.
- **The words you type** in the text panel or in the floating window to have them
  translated. They are sent as you type, at each short pause, without pressing Enter.
- **Your Gemini key**, which tells Google who is asking.

Google also sees your IP address, as for any connection.

Google handles this data under the [Gemini API terms](https://aistudio.google.com/docs/terms). With a
free key, outside the European Economic Area, Switzerland and the United Kingdom, Google may use it
to improve its products, and human reviewers may read it: see the
[key guide](gemini-key.md#free-or-paid). For work or confidential conversations, use a paid key.

By default, the translated voice imitates the timbre of the speaker. Use it responsibly.

### Tell the people you talk to

Make sure the people in the call know that their voice is sent to Google, and agree. In many places
the law requires it.

### What stays on your computer

- **Audio** is not written to disk, with one exception you ask for: in Speak, with the file output,
  the translated voice is kept (60 minutes at most) for you to save or delete.
- **Text**, typed or shown on screen, is only kept in memory: Anyvox never writes it to disk.
- **Your key** is stored in the Windows Credential Manager, never in a file, and is only used to talk
  to Google.
- **Settings, usage totals and logs** stay in `%LOCALAPPDATA%\Anyvox`. Logs never contain audio,
  typed or translated text, or your key.
- **The display engine** of the window (Microsoft WebView2) keeps its own files in
  `%LOCALAPPDATA%\io.github.hotman75.anyvox`.

When you uninstall Anyvox, tick the box that deletes the application data to remove them.

### Other connections

The app contacts GitHub to fetch the current list of languages and the model name: at each start,
every 12 hours for the model name while it runs, and when Google refuses the model. Once installed, it
also looks there for a newer version, at start then every day (every hour while GitHub cannot be
reached): turn it off in Settings > General. Nothing is installed unless you ask. GitHub sees your IP
address, as for any download.

The app never contacts anyvox.app. It does not use Google sign-in.

## The site anyvox.app

The site has no account, no form, no advertising, and sets no cookie of its own.

- **Cloudflare** carries the traffic between you and the site, and protects it: it therefore sees your
  IP address and the pages you ask for. It may set a technical cookie if it has to check that a visit
  is not an attack. See [Cloudflare's privacy policy](https://www.cloudflare.com/privacypolicy/).
- **Visit statistics** use Cloudflare Web Analytics: page viewed, site you came from, country, type of
  device, browser, system and loading times. Cloudflare states that it uses
  [neither cookies nor fingerprinting](https://www.cloudflare.com/web-analytics/) for this. A content
  blocker is enough to refuse it, and the site works the same.
- **The server** is rented from Oracle, in Paris. Its technical log notes the date, the page, the IP
  address, the browser and the previous page, to fix faults and stop abuse. It is deleted after about
  five weeks, eleven for errors.

The links to GitHub, Google and VB-Audio lead to their own sites, with their own rules.

## Your rights

To ask what the server's log holds about you, have it deleted, or object to it, write to
[contact@hotman.fr](mailto:contact@hotman.fr). If you write, your message is only used to answer you.
In the European Union, you can also complain to your data protection authority, in France the
[CNIL](https://www.cnil.fr).

The author of Anyvox has no access to your conversations, your key or your settings. For what Google
receives, ask Google.
